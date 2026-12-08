use std::fs::File;
use std::io::{BufWriter, Cursor};
use std::path::Path;
use std::sync::{Arc, Mutex};

use magnus::{
    function, method, prelude::*,
    scan_args::{get_kwargs, scan_args},
    Error, RArray, RHash, RModule, RString, Ruby, Value,
};
use umya_spreadsheet::{writer, CsvWriterOption, DefinedName, Workbook};

use crate::dimensions::RbProperties;
use crate::state::{
    defined_name_to_hash, lock_wb, parse_col_value, parse_csv_encoding, parse_sheet_index,
    umya_err, xlsx_err, SheetRef, WorkbookHandle, WorkbookInner,
};
use crate::worksheet::RbWorksheet;

#[derive(Clone)]
#[magnus::wrap(class = "UmyaSpreadsheet::Workbook", free_immediately, size)]
pub struct RbWorkbook {
    pub handle: WorkbookHandle,
}

impl RbWorkbook {
    pub fn from_workbook(wb: Workbook) -> Self {
        Self {
            handle: Arc::new(Mutex::new(WorkbookInner::new(wb))),
        }
    }

    fn new() -> Self {
        Self::from_workbook(umya_spreadsheet::new_file())
    }

    fn write(ruby: &Ruby, rb_self: &Self, path: String) -> Result<(), Error> {
        let guard = lock_wb(ruby, &rb_self.handle)?;
        writer::xlsx::write(&guard.wb, Path::new(&path)).map_err(|e| xlsx_err(ruby, e))
    }

    fn write_light(ruby: &Ruby, rb_self: &Self, path: String) -> Result<(), Error> {
        let guard = lock_wb(ruby, &rb_self.handle)?;
        let p = Path::new(&path);
        if p.extension().is_none() {
            let file = File::create(p)
                .map_err(|e| umya_err(ruby, format!("Failed to create {path:?}: {e}")))?;
            writer::xlsx::write_writer_light(&guard.wb, BufWriter::new(file))
                .map_err(|e| xlsx_err(ruby, e))
        } else {
            writer::xlsx::write_light(&guard.wb, p).map_err(|e| xlsx_err(ruby, e))
        }
    }

    fn write_with_password(
        ruby: &Ruby,
        rb_self: &Self,
        path: String,
        password: String,
    ) -> Result<(), Error> {
        let guard = lock_wb(ruby, &rb_self.handle)?;
        let p = Path::new(&path);
        if p.extension().is_none() {
            return Err(umya_err(
                ruby,
                "Path must have a file extension (e.g. '.xlsx') for write_with_password",
            ));
        }
        writer::xlsx::write_with_password(&guard.wb, p, &password)
            .map_err(|e| xlsx_err(ruby, e))
    }

    fn write_with_password_light(
        ruby: &Ruby,
        rb_self: &Self,
        path: String,
        password: String,
    ) -> Result<(), Error> {
        let guard = lock_wb(ruby, &rb_self.handle)?;
        let p = Path::new(&path);
        if p.extension().is_none() {
            return Err(umya_err(
                ruby,
                "Path must have a file extension (e.g. '.xlsx') for write_with_password_light",
            ));
        }
        writer::xlsx::write_with_password_light(&guard.wb, p, &password)
            .map_err(|e| xlsx_err(ruby, e))
    }

    fn to_bytes(ruby: &Ruby, rb_self: &Self) -> Result<RString, Error> {
        let guard = lock_wb(ruby, &rb_self.handle)?;
        let mut buf = Vec::new();
        writer::xlsx::write_writer(&guard.wb, &mut buf).map_err(|e| xlsx_err(ruby, e))?;
        Ok(ruby.str_from_slice(&buf))
    }

    fn to_bytes_light(ruby: &Ruby, rb_self: &Self) -> Result<RString, Error> {
        let guard = lock_wb(ruby, &rb_self.handle)?;
        let mut buf = Vec::new();
        writer::xlsx::write_writer_light(&guard.wb, &mut buf).map_err(|e| xlsx_err(ruby, e))?;
        Ok(ruby.str_from_slice(&buf))
    }

    fn write_csv(ruby: &Ruby, rb_self: &Self, args: &[Value]) -> Result<(), Error> {
        let scanned = scan_args::<(String,), (), (), (), RHash, ()>(args)?;
        let (path,) = scanned.required;
        let kw = get_kwargs::<_, (), (Option<Value>, Option<bool>, Option<String>), ()>(
            scanned.keywords,
            &[],
            &["encoding", "trim", "wrap_with"],
        )?;
        let (encoding_opt, trim_opt, wrap_opt) = kw.optional;

        let mut option = CsvWriterOption::default();
        if let Some(enc_val) = encoding_opt {
            option.set_csv_encode_value(parse_csv_encoding(ruby, enc_val)?);
        }
        if let Some(trim) = trim_opt {
            option.set_do_trim(trim);
        }
        if let Some(wrap) = wrap_opt {
            option.set_wrap_with_char(wrap);
        }

        let mut guard = lock_wb(ruby, &rb_self.handle)?;
        // Ensure active sheet is deserialized before CsvWriter accesses active_sheet().
        crate::state::catch_panic(ruby, || {
            let _ = guard.wb.active_sheet_mut();
            Ok(())
        })?;

        let p = Path::new(&path);
        let mut cursor = Cursor::new(Vec::new());
        writer::csv::write_writer(&guard.wb, &mut cursor, &option)
            .map_err(|e| xlsx_err(ruby, e))?;
        std::fs::write(p, cursor.into_inner())
            .map_err(|e| umya_err(ruby, format!("Failed to write CSV {path:?}: {e}")))?;
        Ok(())
    }

    fn sheet_count(ruby: &Ruby, rb_self: &Self) -> Result<usize, Error> {
        let guard = lock_wb(ruby, &rb_self.handle)?;
        Ok(guard.wb.sheet_count())
    }

    fn sheet_names(ruby: &Ruby, rb_self: &Self) -> Result<Vec<String>, Error> {
        let guard = lock_wb(ruby, &rb_self.handle)?;
        Ok(guard
            .wb
            .sheet_collection_no_check()
            .iter()
            .map(|s| s.name().to_string())
            .collect())
    }

    fn sheets(ruby: &Ruby, rb_self: &Self) -> Result<RArray, Error> {
        let guard = lock_wb(ruby, &rb_self.handle)?;
        let arr = ruby.ary_new();
        for &id in &guard.sheet_ids {
            arr.push(RbWorksheet::new(SheetRef {
                wb: rb_self.handle.clone(),
                id,
            }))?;
        }
        Ok(arr)
    }

    fn sheet(ruby: &Ruby, rb_self: &Self, selector: Value) -> Result<RbWorksheet, Error> {
        let mut guard = lock_wb(ruby, &rb_self.handle)?;
        let idx = parse_sheet_index(ruby, &guard, selector)?;
        crate::state::sheet_mut_checked(ruby, &mut guard.wb, idx)?;
        let id = guard
            .id_for_index(idx)
            .ok_or_else(|| umya_err(ruby, "Internal sheet ID mismatch"))?;
        Ok(RbWorksheet::new(SheetRef {
            wb: rb_self.handle.clone(),
            id,
        }))
    }

    fn active_sheet(ruby: &Ruby, rb_self: &Self) -> Result<RbWorksheet, Error> {
        let mut guard = lock_wb(ruby, &rb_self.handle)?;
        let idx = guard.wb.workbook_view().active_tab() as usize;
        if idx >= guard.wb.sheet_count() {
            return Err(umya_err(ruby, "Active sheet index out of range"));
        }
        crate::state::sheet_mut_checked(ruby, &mut guard.wb, idx)?;
        let id = guard
            .id_for_index(idx)
            .ok_or_else(|| umya_err(ruby, "Internal sheet ID mismatch"))?;
        Ok(RbWorksheet::new(SheetRef {
            wb: rb_self.handle.clone(),
            id,
        }))
    }

    fn active_sheet_index(ruby: &Ruby, rb_self: &Self) -> Result<u32, Error> {
        let guard = lock_wb(ruby, &rb_self.handle)?;
        Ok(guard.wb.workbook_view().active_tab())
    }

    fn set_active_sheet(ruby: &Ruby, rb_self: &Self, index: u32) -> Result<(), Error> {
        let mut guard = lock_wb(ruby, &rb_self.handle)?;
        if (index as usize) >= guard.wb.sheet_count() {
            return Err(umya_err(ruby, format!("Sheet index out of range: {index}")));
        }
        guard.wb.set_active_sheet(index);
        Ok(())
    }

    fn new_sheet(ruby: &Ruby, rb_self: &Self, name: String) -> Result<RbWorksheet, Error> {
        let mut guard = lock_wb(ruby, &rb_self.handle)?;
        guard
            .wb
            .new_sheet(name)
            .map_err(|e| xlsx_err(ruby, e))?;
        let id = guard.push_id();
        Ok(RbWorksheet::new(SheetRef {
            wb: rb_self.handle.clone(),
            id,
        }))
    }

    fn clone_sheet(
        ruby: &Ruby,
        rb_self: &Self,
        source: Value,
        new_name: String,
    ) -> Result<RbWorksheet, Error> {
        let mut guard = lock_wb(ruby, &rb_self.handle)?;
        let idx = parse_sheet_index(ruby, &guard, source)?;
        let mut cloned = crate::state::sheet_mut_checked(ruby, &mut guard.wb, idx)?.clone();
        cloned.set_name(new_name);
        guard
            .wb
            .add_sheet(cloned)
            .map_err(|e| xlsx_err(ruby, e))?;
        let id = guard.push_id();
        Ok(RbWorksheet::new(SheetRef {
            wb: rb_self.handle.clone(),
            id,
        }))
    }

    fn remove_sheet(ruby: &Ruby, rb_self: &Self, selector: Value) -> Result<(), Error> {
        let mut guard = lock_wb(ruby, &rb_self.handle)?;
        let idx = parse_sheet_index(ruby, &guard, selector)?;
        guard
            .wb
            .remove_sheet(idx)
            .map_err(|e| xlsx_err(ruby, e))?;
        guard.sheet_ids.remove(idx);
        Ok(())
    }

    fn set_sheet_name(
        ruby: &Ruby,
        rb_self: &Self,
        selector: Value,
        new_name: String,
    ) -> Result<(), Error> {
        let mut guard = lock_wb(ruby, &rb_self.handle)?;
        let idx = parse_sheet_index(ruby, &guard, selector)?;
        guard
            .wb
            .set_sheet_name(idx, new_name)
            .map_err(|e| xlsx_err(ruby, e))
    }

    fn read_sheet(ruby: &Ruby, rb_self: &Self, selector: Value) -> Result<(), Error> {
        let mut guard = lock_wb(ruby, &rb_self.handle)?;
        let idx = parse_sheet_index(ruby, &guard, selector)?;
        crate::state::catch_panic(ruby, || {
            guard.wb.read_sheet(idx);
            Ok(())
        })
    }

    fn read_sheet_collection(ruby: &Ruby, rb_self: &Self) -> Result<(), Error> {
        let mut guard = lock_wb(ruby, &rb_self.handle)?;
        crate::state::catch_panic(ruby, || {
            guard.wb.read_sheet_collection();
            Ok(())
        })
    }

    fn insert_new_row(ruby: &Ruby, rb_self: &Self, args: &[Value]) -> Result<(), Error> {
        let scanned = scan_args::<(String, u32), (Option<u32>,), (), (), (), ()>(args)?;
        let (sheet_name, row_index) = scanned.required;
        let (num_rows,) = scanned.optional;
        let mut guard = lock_wb(ruby, &rb_self.handle)?;
        guard
            .wb
            .insert_new_row(&sheet_name, row_index, num_rows.unwrap_or(1));
        Ok(())
    }

    fn insert_new_column(ruby: &Ruby, rb_self: &Self, args: &[Value]) -> Result<(), Error> {
        let scanned = scan_args::<(String, Value), (Option<u32>,), (), (), (), ()>(args)?;
        let (sheet_name, col_val) = scanned.required;
        let col_idx = parse_col_value(ruby, col_val)?;
        let (num_cols,) = scanned.optional;
        let mut guard = lock_wb(ruby, &rb_self.handle)?;
        guard
            .wb
            .insert_new_column_by_index(&sheet_name, col_idx, num_cols.unwrap_or(1));
        Ok(())
    }

    fn remove_row(ruby: &Ruby, rb_self: &Self, args: &[Value]) -> Result<(), Error> {
        let scanned = scan_args::<(String, u32), (Option<u32>,), (), (), (), ()>(args)?;
        let (sheet_name, row_index) = scanned.required;
        let (num_rows,) = scanned.optional;
        let mut guard = lock_wb(ruby, &rb_self.handle)?;
        guard
            .wb
            .remove_row(&sheet_name, row_index, num_rows.unwrap_or(1));
        Ok(())
    }

    fn remove_column(ruby: &Ruby, rb_self: &Self, args: &[Value]) -> Result<(), Error> {
        let scanned = scan_args::<(String, Value), (Option<u32>,), (), (), (), ()>(args)?;
        let (sheet_name, col_val) = scanned.required;
        let col_idx = parse_col_value(ruby, col_val)?;
        let (num_cols,) = scanned.optional;
        let mut guard = lock_wb(ruby, &rb_self.handle)?;
        guard
            .wb
            .remove_column_by_index(&sheet_name, col_idx, num_cols.unwrap_or(1));
        Ok(())
    }

    fn properties(&self) -> RbProperties {
        RbProperties {
            wb: self.handle.clone(),
        }
    }

    fn date1904(ruby: &Ruby, rb_self: &Self) -> Result<bool, Error> {
        let guard = lock_wb(ruby, &rb_self.handle)?;
        Ok(guard.wb.date1904())
    }

    fn set_date1904(ruby: &Ruby, rb_self: &Self, val: bool) -> Result<(), Error> {
        let mut guard = lock_wb(ruby, &rb_self.handle)?;
        guard.wb.set_date1904(val);
        Ok(())
    }

    fn code_name(ruby: &Ruby, rb_self: &Self) -> Result<Option<String>, Error> {
        let guard = lock_wb(ruby, &rb_self.handle)?;
        Ok(guard.wb.code_name().map(str::to_string))
    }

    fn set_code_name(ruby: &Ruby, rb_self: &Self, name: String) -> Result<(), Error> {
        let mut guard = lock_wb(ruby, &rb_self.handle)?;
        guard.wb.set_code_name(name);
        Ok(())
    }

    fn has_macros(ruby: &Ruby, rb_self: &Self) -> Result<bool, Error> {
        let guard = lock_wb(ruby, &rb_self.handle)?;
        Ok(guard.wb.has_macros())
    }

    fn macros_code(ruby: &Ruby, rb_self: &Self) -> Result<Option<RString>, Error> {
        let guard = lock_wb(ruby, &rb_self.handle)?;
        Ok(guard.wb.macros_code().map(|b| ruby.str_from_slice(b)))
    }

    fn set_macros_code(ruby: &Ruby, rb_self: &Self, bytes: RString) -> Result<(), Error> {
        let data = unsafe { bytes.as_slice() }.to_vec();
        let mut guard = lock_wb(ruby, &rb_self.handle)?;
        guard.wb.set_macros_code(data);
        Ok(())
    }

    fn remove_macros_code(ruby: &Ruby, rb_self: &Self) -> Result<(), Error> {
        let mut guard = lock_wb(ruby, &rb_self.handle)?;
        guard.wb.remove_macros_code();
        Ok(())
    }

    fn defined_names(ruby: &Ruby, rb_self: &Self) -> Result<RArray, Error> {
        let mut guard = lock_wb(ruby, &rb_self.handle)?;
        let arr = ruby.ary_new();
        for dn in guard.wb.defined_names() {
            arr.push(defined_name_to_hash(ruby, dn)?)?;
        }
        let count = guard.wb.sheet_count();
        for idx in 0..count {
            let sheet = crate::state::sheet_mut_checked(ruby, &mut guard.wb, idx)?;
            for dn in sheet.defined_names() {
                arr.push(defined_name_to_hash(ruby, dn)?)?;
            }
        }
        Ok(arr)
    }

    fn add_defined_name(ruby: &Ruby, rb_self: &Self, args: &[Value]) -> Result<(), Error> {
        let scanned = scan_args::<(String, String), (Option<u32>,), (), (), (), ()>(args)?;
        let (name, address) = scanned.required;
        let (local_sheet_id,) = scanned.optional;
        let mut dn = DefinedName::default();
        dn.set_name(name);
        dn.set_address(address);
        if let Some(sid) = local_sheet_id {
            dn.set_local_sheet_id(sid);
        }
        let mut guard = lock_wb(ruby, &rb_self.handle)?;
        guard.wb.add_defined_names(dn);
        Ok(())
    }

    fn cell_value_by_address(
        ruby: &Ruby,
        rb_self: &Self,
        address: String,
    ) -> Result<Vec<String>, Error> {
        let guard = lock_wb(ruby, &rb_self.handle)?;
        Ok(guard
            .wb
            .cell_value_by_address(&address)
            .into_iter()
            .map(|cv| cv.value().into_owned())
            .collect())
    }

    fn protected(ruby: &Ruby, rb_self: &Self) -> Result<bool, Error> {
        let guard = lock_wb(ruby, &rb_self.handle)?;
        Ok(guard.wb.workbook_protection().is_some())
    }

    fn protect(ruby: &Ruby, rb_self: &Self, args: &[Value]) -> Result<(), Error> {
        let scanned = scan_args::<(), (), (), (), RHash, ()>(args)?;
        let kw = get_kwargs::<
            _,
            (),
            (Option<String>, Option<bool>, Option<bool>, Option<bool>),
            (),
        >(
            scanned.keywords,
            &[],
            &["password", "lock_structure", "lock_windows", "lock_revision"],
        )?;
        let (pw_opt, lock_structure, lock_windows, lock_revision) = kw.optional;
        let mut guard = lock_wb(ruby, &rb_self.handle)?;
        let prot = guard.wb.workbook_protection_mut();
        prot.set_lock_structure(lock_structure.unwrap_or(true));
        if let Some(lw) = lock_windows {
            prot.set_lock_windows(lw);
        }
        if let Some(lr) = lock_revision {
            prot.set_lock_revision(lr);
        }
        if let Some(pw) = pw_opt {
            prot.set_workbook_password(&pw);
        }
        Ok(())
    }

    fn unprotect(ruby: &Ruby, rb_self: &Self) -> Result<(), Error> {
        let mut guard = lock_wb(ruby, &rb_self.handle)?;
        guard.wb.remove_workbook_protection();
        Ok(())
    }

    fn inspect(ruby: &Ruby, rb_self: &Self) -> Result<String, Error> {
        let names = Self::sheet_names(ruby, rb_self).unwrap_or_default();
        Ok(format!(
            "#<UmyaSpreadsheet::Workbook sheets={:?}>",
            names
        ))
    }
}

pub fn define(ruby: &Ruby, module: &RModule) -> Result<(), Error> {
    let cls = module.define_class("Workbook", ruby.class_object())?;
    cls.define_singleton_method("new", function!(RbWorkbook::new, 0))?;
    cls.define_method("write", method!(RbWorkbook::write, 1))?;
    cls.define_method("write_light", method!(RbWorkbook::write_light, 1))?;
    cls.define_method(
        "write_with_password",
        method!(RbWorkbook::write_with_password, 2),
    )?;
    cls.define_method(
        "write_with_password_light",
        method!(RbWorkbook::write_with_password_light, 2),
    )?;
    cls.define_method("to_bytes", method!(RbWorkbook::to_bytes, 0))?;
    cls.define_method("to_bytes_light", method!(RbWorkbook::to_bytes_light, 0))?;
    cls.define_method("write_csv", method!(RbWorkbook::write_csv, -1))?;
    cls.define_method("sheet_count", method!(RbWorkbook::sheet_count, 0))?;
    cls.define_method("sheet_names", method!(RbWorkbook::sheet_names, 0))?;
    cls.define_method("sheets", method!(RbWorkbook::sheets, 0))?;
    cls.define_method("sheet", method!(RbWorkbook::sheet, 1))?;
    cls.define_method("[]", method!(RbWorkbook::sheet, 1))?;
    cls.define_method("active_sheet", method!(RbWorkbook::active_sheet, 0))?;
    cls.define_method(
        "active_sheet_index",
        method!(RbWorkbook::active_sheet_index, 0),
    )?;
    cls.define_method("set_active_sheet", method!(RbWorkbook::set_active_sheet, 1))?;
    cls.define_method("active_sheet=", method!(RbWorkbook::set_active_sheet, 1))?;
    cls.define_method("new_sheet", method!(RbWorkbook::new_sheet, 1))?;
    cls.define_method("clone_sheet", method!(RbWorkbook::clone_sheet, 2))?;
    cls.define_method("remove_sheet", method!(RbWorkbook::remove_sheet, 1))?;
    cls.define_method("set_sheet_name", method!(RbWorkbook::set_sheet_name, 2))?;
    cls.define_method("read_sheet", method!(RbWorkbook::read_sheet, 1))?;
    cls.define_method(
        "read_sheet_collection",
        method!(RbWorkbook::read_sheet_collection, 0),
    )?;
    cls.define_method("insert_new_row", method!(RbWorkbook::insert_new_row, -1))?;
    cls.define_method(
        "insert_new_column",
        method!(RbWorkbook::insert_new_column, -1),
    )?;
    cls.define_method("remove_row", method!(RbWorkbook::remove_row, -1))?;
    cls.define_method("remove_column", method!(RbWorkbook::remove_column, -1))?;
    cls.define_method("properties", method!(RbWorkbook::properties, 0))?;
    cls.define_method("date1904?", method!(RbWorkbook::date1904, 0))?;
    cls.define_method("date1904", method!(RbWorkbook::date1904, 0))?;
    cls.define_method("date1904=", method!(RbWorkbook::set_date1904, 1))?;
    cls.define_method("code_name", method!(RbWorkbook::code_name, 0))?;
    cls.define_method("code_name=", method!(RbWorkbook::set_code_name, 1))?;
    cls.define_method("has_macros?", method!(RbWorkbook::has_macros, 0))?;
    cls.define_method("macros_code", method!(RbWorkbook::macros_code, 0))?;
    cls.define_method("macros_code=", method!(RbWorkbook::set_macros_code, 1))?;
    cls.define_method(
        "remove_macros_code",
        method!(RbWorkbook::remove_macros_code, 0),
    )?;
    cls.define_method("defined_names", method!(RbWorkbook::defined_names, 0))?;
    cls.define_method("add_defined_name", method!(RbWorkbook::add_defined_name, -1))?;
    cls.define_method(
        "cell_value_by_address",
        method!(RbWorkbook::cell_value_by_address, 1),
    )?;
    cls.define_method("protected?", method!(RbWorkbook::protected, 0))?;
    cls.define_method("protect", method!(RbWorkbook::protect, -1))?;
    cls.define_method("unprotect", method!(RbWorkbook::unprotect, 0))?;
    cls.define_method("inspect", method!(RbWorkbook::inspect, 0))?;

    Ok(())
}
