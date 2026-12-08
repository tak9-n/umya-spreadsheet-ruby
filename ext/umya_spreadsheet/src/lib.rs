mod cell;
mod dimensions;
mod state;
mod style;
mod workbook;
mod worksheet;

use std::io::Cursor;
use std::path::Path;

use magnus::{function, prelude::*, Error, RArray, RString, Ruby, Value};
use umya_spreadsheet::helper::coordinate::{
    column_index_from_string as umya_col_idx_from_str,
    coordinate_from_index as umya_coord_from_idx,
    string_from_column_index as umya_str_from_col_idx,
};
use umya_spreadsheet::{reader, writer};

use crate::state::{catch_panic, cell_to_ruby_value, parse_coord_value, umya_err, xlsx_err};
use crate::workbook::RbWorkbook;

fn new_file() -> RbWorkbook {
    RbWorkbook::from_workbook(umya_spreadsheet::new_file())
}

fn new_file_empty_worksheet() -> RbWorkbook {
    RbWorkbook::from_workbook(umya_spreadsheet::new_file_empty_worksheet())
}

fn read(ruby: &Ruby, path: String) -> Result<RbWorkbook, Error> {
    let wb = catch_panic(ruby, || {
        reader::xlsx::read(Path::new(&path)).map_err(|e| xlsx_err(ruby, e))
    })?;
    Ok(RbWorkbook::from_workbook(wb))
}

fn lazy_read(ruby: &Ruby, path: String) -> Result<RbWorkbook, Error> {
    let wb = catch_panic(ruby, || {
        reader::xlsx::lazy_read(Path::new(&path)).map_err(|e| xlsx_err(ruby, e))
    })?;
    Ok(RbWorkbook::from_workbook(wb))
}

fn read_bytes(ruby: &Ruby, bytes: RString) -> Result<RbWorkbook, Error> {
    let data = unsafe { bytes.as_slice() }.to_vec();
    let wb = catch_panic(ruby, || {
        reader::xlsx::read_reader(Cursor::new(data), true).map_err(|e| xlsx_err(ruby, e))
    })?;
    Ok(RbWorkbook::from_workbook(wb))
}

fn lazy_read_bytes(ruby: &Ruby, bytes: RString) -> Result<RbWorkbook, Error> {
    let data = unsafe { bytes.as_slice() }.to_vec();
    let wb = catch_panic(ruby, || {
        reader::xlsx::read_reader(Cursor::new(data), false).map_err(|e| xlsx_err(ruby, e))
    })?;
    Ok(RbWorkbook::from_workbook(wb))
}

fn read_sheet_by_name_stream(
    ruby: &Ruby,
    path: String,
    sheet_name: String,
) -> Result<Value, Error> {
    let has_block = ruby.block_given();
    let collected: RArray = ruby.ary_new();
    let mut callback_err: Option<Error> = None;

    let res = catch_panic(ruby, || Ok(reader::xlsx::read_sheet_by_name_stream(Path::new(&path), &sheet_name, |cell| {
        if callback_err.is_some() {
            return;
        }
        let build_hash = || -> Result<Value, Error> {
            let h = ruby.hash_new();
            let col = cell.coordinate().col_num();
            let row = cell.coordinate().row_num();
            h.aset(ruby.to_symbol("coordinate"), umya_coord_from_idx(col, row))?;
            h.aset(ruby.to_symbol("col"), col)?;
            h.aset(ruby.to_symbol("row"), row)?;
            h.aset(ruby.to_symbol("value"), cell.value().as_ref())?;
            h.aset(ruby.to_symbol("typed_value"), cell_to_ruby_value(ruby, cell)?)?;
            h.aset(ruby.to_symbol("value_number"), cell.value_number())?;
            h.aset(ruby.to_symbol("formatted_value"), cell.formatted_value())?;
            h.aset(ruby.to_symbol("data_type"), cell.data_type())?;
            h.aset(ruby.to_symbol("is_formula"), cell.is_formula())?;
            h.aset(ruby.to_symbol("formula"), cell.formula())?;
            Ok(h.as_value())
        };
        match build_hash() {
            Ok(h) => {
                if has_block {
                    if let Err(e) = ruby.yield_value::<Value, Value>(h) {
                        callback_err = Some(e);
                    }
                } else if let Err(e) = collected.push(h) {
                    callback_err = Some(e);
                }
            }
            Err(e) => callback_err = Some(e),
        }
    })))?;

    if let Some(e) = callback_err {
        return Err(e);
    }
    res.map_err(|e| xlsx_err(ruby, e))?;

    if has_block {
        Ok(ruby.qnil().as_value())
    } else {
        Ok(collected.as_value())
    }
}

fn set_password(
    ruby: &Ruby,
    from_path: String,
    to_path: String,
    password: String,
) -> Result<(), Error> {
    let from = Path::new(&from_path);
    if !from.exists() {
        return Err(umya_err(ruby, format!("Source file not found: {from_path:?}")));
    }
    writer::xlsx::set_password(from, Path::new(&to_path), &password)
        .map_err(|e| xlsx_err(ruby, e))
}

fn column_index_from_string(ruby: &Ruby, col: String) -> Result<u32, Error> {
    let trimmed = col.trim();
    if trimmed.is_empty() || !trimmed.chars().all(|c| c.is_ascii_alphabetic()) {
        return Err(umya_err(ruby, format!("Invalid column name: {col:?}")));
    }
    if trimmed.len() > 3 {
        return Err(umya_err(ruby, format!("Column name too long: {col:?}")));
    }
    Ok(umya_col_idx_from_str(&trimmed.to_ascii_uppercase()))
}

fn string_from_column_index(ruby: &Ruby, index: u32) -> Result<String, Error> {
    if index < 1 {
        return Err(umya_err(ruby, "Column index must be >= 1"));
    }
    Ok(umya_str_from_col_idx(index))
}

fn coordinate_from_index(ruby: &Ruby, col: u32, row: u32) -> Result<String, Error> {
    if col < 1 || row < 1 {
        return Err(umya_err(ruby, "Column and row indices must be >= 1"));
    }
    Ok(umya_coord_from_idx(col, row))
}

fn index_from_coordinate(ruby: &Ruby, coord: String) -> Result<(u32, u32), Error> {
    parse_coord_value(ruby, ruby.str_new(&coord).as_value())
}

#[magnus::init]
fn init(ruby: &Ruby) -> Result<(), Error> {
    let module = ruby.define_module("UmyaSpreadsheet")?;
    module.define_error("Error", ruby.exception_standard_error())?;

    module.define_singleton_method("new_file", function!(new_file, 0))?;
    module.define_singleton_method(
        "new_file_empty_worksheet",
        function!(new_file_empty_worksheet, 0),
    )?;
    module.define_singleton_method("read", function!(read, 1))?;
    module.define_singleton_method("lazy_read", function!(lazy_read, 1))?;
    module.define_singleton_method("read_bytes", function!(read_bytes, 1))?;
    module.define_singleton_method("lazy_read_bytes", function!(lazy_read_bytes, 1))?;
    module.define_singleton_method(
        "read_sheet_by_name_stream",
        function!(read_sheet_by_name_stream, 2),
    )?;
    module.define_singleton_method("set_password", function!(set_password, 3))?;
    module.define_singleton_method(
        "column_index_from_string",
        function!(column_index_from_string, 1),
    )?;
    module.define_singleton_method(
        "string_from_column_index",
        function!(string_from_column_index, 1),
    )?;
    module.define_singleton_method("coordinate_from_index", function!(coordinate_from_index, 2))?;
    module.define_singleton_method("index_from_coordinate", function!(index_from_coordinate, 1))?;

    workbook::define(ruby, &module)?;
    worksheet::define(ruby, &module)?;
    cell::define(ruby, &module)?;
    style::define(ruby, &module)?;
    dimensions::define(ruby, &module)?;

    Ok(())
}
