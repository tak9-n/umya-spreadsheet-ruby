use std::fs;
use std::path::Path;

use magnus::{
    method, prelude::*, scan_args::scan_args, Error, RArray, RModule, RString, Ruby, TryConvert,
    Value,
};
use umya_spreadsheet::{
    helper::coordinate::coordinate_from_index,
    structs::drawing::spreadsheet::MarkerType,
    Comment, Image, Pane, PaneStateValues, PaneValues, SheetView, Table,
};

use crate::cell::RbCell;
use crate::dimensions::{RbColumn, RbPageMargins, RbPageSetup, RbRow};
use crate::state::{
    cell_to_ruby_value, defined_name_to_hash, parse_col_value, parse_coord_args,
    parse_coord_value, parse_sheet_state, set_cell_ruby_value, sheet_state_to_str, umya_err,
    validate_hex_color, SheetRef, StyleOwner,
};
use crate::style::RbStyle;

#[derive(Clone)]
#[magnus::wrap(class = "UmyaSpreadsheet::Worksheet", free_immediately, size)]
pub struct RbWorksheet {
    pub sheet: SheetRef,
}

impl RbWorksheet {
    pub fn new(sheet: SheetRef) -> Self {
        Self { sheet }
    }

    fn name(ruby: &Ruby, rb_self: &Self) -> Result<String, Error> {
        rb_self.sheet.with_sheet(ruby, |ws| Ok(ws.name().to_string()))
    }

    fn set_name(ruby: &Ruby, rb_self: &Self, name: String) -> Result<(), Error> {
        let mut guard = crate::state::lock_wb(ruby, &rb_self.sheet.wb)?;
        let idx = guard
            .index_for_id(rb_self.sheet.id)
            .ok_or_else(|| umya_err(ruby, "Worksheet no longer exists in workbook"))?;
        guard
            .wb
            .set_sheet_name(idx, name)
            .map_err(|e| crate::state::xlsx_err(ruby, e))
    }

    fn sheet_id(ruby: &Ruby, rb_self: &Self) -> Result<String, Error> {
        rb_self
            .sheet
            .with_sheet(ruby, |ws| Ok(ws.sheet_id().to_string()))
    }

    fn state(ruby: &Ruby, rb_self: &Self) -> Result<String, Error> {
        rb_self
            .sheet
            .with_sheet(ruby, |ws| Ok(sheet_state_to_str(ws.state()).to_string()))
    }

    fn set_state(ruby: &Ruby, rb_self: &Self, val: Value) -> Result<(), Error> {
        let state = parse_sheet_state(ruby, val)?;
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.set_state(state);
            Ok(())
        })
    }

    fn active_cell(ruby: &Ruby, rb_self: &Self) -> Result<String, Error> {
        rb_self
            .sheet
            .with_sheet(ruby, |ws| Ok(ws.active_cell().to_string()))
    }

    fn set_active_cell(ruby: &Ruby, rb_self: &Self, coord: Value) -> Result<(), Error> {
        let (c, r) = parse_coord_value(ruby, coord)?;
        let s = coordinate_from_index(c, r);
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.set_active_cell(s);
            Ok(())
        })
    }

    fn code_name(ruby: &Ruby, rb_self: &Self) -> Result<Option<String>, Error> {
        rb_self
            .sheet
            .with_sheet(ruby, |ws| Ok(ws.code_name().map(str::to_string)))
    }

    fn set_code_name(ruby: &Ruby, rb_self: &Self, name: String) -> Result<(), Error> {
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.set_code_name(name);
            Ok(())
        })
    }

    fn tab_color(ruby: &Ruby, rb_self: &Self) -> Result<Option<String>, Error> {
        rb_self
            .sheet
            .with_sheet(ruby, |ws| Ok(ws.tab_color().map(|c| c.argb_str())))
    }

    fn set_tab_color(ruby: &Ruby, rb_self: &Self, hex: String) -> Result<(), Error> {
        let valid = validate_hex_color(ruby, &hex)?;
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.tab_color_mut().set_argb_str(valid);
            Ok(())
        })
    }

    fn remove_tab_color(ruby: &Ruby, rb_self: &Self) -> Result<(), Error> {
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.remove_tab_color();
            Ok(())
        })
    }

    fn highest_column(ruby: &Ruby, rb_self: &Self) -> Result<u32, Error> {
        rb_self
            .sheet
            .with_sheet(ruby, |ws| Ok(ws.highest_column()))
    }

    fn highest_row(ruby: &Ruby, rb_self: &Self) -> Result<u32, Error> {
        rb_self.sheet.with_sheet(ruby, |ws| Ok(ws.highest_row()))
    }

    fn highest_column_and_row(ruby: &Ruby, rb_self: &Self) -> Result<(u32, u32), Error> {
        rb_self
            .sheet
            .with_sheet(ruby, |ws| Ok(ws.highest_column_and_row()))
    }

    fn calculate_worksheet_dimension(ruby: &Ruby, rb_self: &Self) -> Result<String, Error> {
        rb_self
            .sheet
            .with_sheet(ruby, |ws| Ok(ws.calculate_worksheet_dimension()))
    }

    fn has_sheet_data(ruby: &Ruby, rb_self: &Self) -> Result<bool, Error> {
        rb_self
            .sheet
            .with_sheet(ruby, |ws| Ok(ws.has_sheet_data()))
    }

    fn has_cell(ruby: &Ruby, rb_self: &Self, args: &[Value]) -> Result<bool, Error> {
        let coord = parse_coord_args(ruby, args)?;
        rb_self
            .sheet
            .with_sheet(ruby, |ws| Ok(ws.cell(coord).is_some()))
    }

    fn cell(ruby: &Ruby, rb_self: &Self, args: &[Value]) -> Result<RbCell, Error> {
        let coord = parse_coord_args(ruby, args)?;
        Ok(RbCell::new(rb_self.sheet.clone(), coord))
    }

    fn value(ruby: &Ruby, rb_self: &Self, args: &[Value]) -> Result<String, Error> {
        let coord = parse_coord_args(ruby, args)?;
        rb_self.sheet.with_sheet(ruby, |ws| Ok(ws.value(coord)))
    }

    fn value_number(ruby: &Ruby, rb_self: &Self, args: &[Value]) -> Result<Option<f64>, Error> {
        let coord = parse_coord_args(ruby, args)?;
        rb_self
            .sheet
            .with_sheet(ruby, |ws| Ok(ws.value_number(coord)))
    }

    fn formatted_value(ruby: &Ruby, rb_self: &Self, args: &[Value]) -> Result<String, Error> {
        let coord = parse_coord_args(ruby, args)?;
        rb_self
            .sheet
            .with_sheet(ruby, |ws| Ok(ws.formatted_value(coord)))
    }

    fn typed_value(ruby: &Ruby, rb_self: &Self, args: &[Value]) -> Result<Value, Error> {
        let coord = parse_coord_args(ruby, args)?;
        rb_self.sheet.with_sheet(ruby, |ws| match ws.cell(coord) {
            Some(c) => cell_to_ruby_value(ruby, c),
            None => Ok(ruby.qnil().as_value()),
        })
    }

    fn aset(ruby: &Ruby, rb_self: &Self, args: &[Value]) -> Result<Value, Error> {
        let (coord, val) = match args.len() {
            2 => (parse_coord_value(ruby, args[0])?, args[1]),
            3 => {
                let col = parse_col_value(ruby, args[0])?;
                let row = u32::try_convert(args[1])?;
                if row < 1 {
                    return Err(umya_err(ruby, "Row index must be >= 1"));
                }
                ((col, row), args[2])
            }
            _ => {
                return Err(Error::new(
                    ruby.exception_arg_error(),
                    format!("wrong number of arguments (given {}, expected 2..3)", args.len()),
                ));
            }
        };
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            let cell = ws.cell_mut(coord);
            set_cell_ruby_value(ruby, cell, val)?;
            Ok(val)
        })
    }

    fn set_value(ruby: &Ruby, rb_self: &Self, coord_val: Value, val: String) -> Result<(), Error> {
        let coord = parse_coord_value(ruby, coord_val)?;
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.cell_mut(coord).set_value(val);
            Ok(())
        })
    }

    fn set_value_string(
        ruby: &Ruby,
        rb_self: &Self,
        coord_val: Value,
        val: String,
    ) -> Result<(), Error> {
        let coord = parse_coord_value(ruby, coord_val)?;
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.cell_mut(coord).set_value_string(val);
            Ok(())
        })
    }

    fn set_value_number(
        ruby: &Ruby,
        rb_self: &Self,
        coord_val: Value,
        val: f64,
    ) -> Result<(), Error> {
        let coord = parse_coord_value(ruby, coord_val)?;
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.cell_mut(coord).set_value_number(val);
            Ok(())
        })
    }

    fn set_value_bool(
        ruby: &Ruby,
        rb_self: &Self,
        coord_val: Value,
        val: bool,
    ) -> Result<(), Error> {
        let coord = parse_coord_value(ruby, coord_val)?;
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.cell_mut(coord).set_value_bool(val);
            Ok(())
        })
    }

    fn set_formula(
        ruby: &Ruby,
        rb_self: &Self,
        coord_val: Value,
        formula: String,
    ) -> Result<(), Error> {
        let coord = parse_coord_value(ruby, coord_val)?;
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.cell_mut(coord).set_formula(formula);
            Ok(())
        })
    }

    fn remove_cell(ruby: &Ruby, rb_self: &Self, args: &[Value]) -> Result<bool, Error> {
        let coord = parse_coord_args(ruby, args)?;
        rb_self
            .sheet
            .with_sheet_mut(ruby, |ws| Ok(ws.remove_cell(coord)))
    }

    fn cells(ruby: &Ruby, rb_self: &Self) -> Result<RArray, Error> {
        rb_self.sheet.with_sheet(ruby, |ws| {
            let arr = ruby.ary_new();
            for c in ws.cells_sorted() {
                let coord = (c.coordinate().col_num(), c.coordinate().row_num());
                arr.push(RbCell::new(rb_self.sheet.clone(), coord))?;
            }
            Ok(arr)
        })
    }

    fn row_cells(ruby: &Ruby, rb_self: &Self, row_num: u32) -> Result<RArray, Error> {
        if row_num < 1 {
            return Err(umya_err(ruby, "Row index must be >= 1"));
        }
        rb_self.sheet.with_sheet(ruby, |ws| {
            let mut cells = ws.collection_by_row(row_num);
            cells.sort_by_key(|c| c.coordinate().col_num());
            let arr = ruby.ary_new();
            for c in cells {
                let coord = (c.coordinate().col_num(), c.coordinate().row_num());
                arr.push(RbCell::new(rb_self.sheet.clone(), coord))?;
            }
            Ok(arr)
        })
    }

    fn column_cells(ruby: &Ruby, rb_self: &Self, col_val: Value) -> Result<RArray, Error> {
        let col_num = parse_col_value(ruby, col_val)?;
        rb_self.sheet.with_sheet(ruby, |ws| {
            let mut cells = ws.collection_by_column(col_num);
            cells.sort_by_key(|c| c.coordinate().row_num());
            let arr = ruby.ary_new();
            for c in cells {
                let coord = (c.coordinate().col_num(), c.coordinate().row_num());
                arr.push(RbCell::new(rb_self.sheet.clone(), coord))?;
            }
            Ok(arr)
        })
    }

    fn cell_values_by_range(
        ruby: &Ruby,
        rb_self: &Self,
        range: String,
    ) -> Result<Vec<String>, Error> {
        rb_self.sheet.with_sheet(ruby, |ws| {
            Ok(ws
                .cell_value_by_range(&range)
                .into_iter()
                .map(|cv| cv.value().into_owned())
                .collect())
        })
    }

    fn style(ruby: &Ruby, rb_self: &Self, args: &[Value]) -> Result<RbStyle, Error> {
        let coord = parse_coord_args(ruby, args)?;
        Ok(RbStyle::from_owner(StyleOwner::Cell {
            sheet: rb_self.sheet.clone(),
            coord,
        }))
    }

    fn set_style(
        ruby: &Ruby,
        rb_self: &Self,
        coord_val: Value,
        style: &RbStyle,
    ) -> Result<(), Error> {
        let coord = parse_coord_value(ruby, coord_val)?;
        let cloned = style.owner.clone_style(ruby)?;
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.set_style(coord, cloned);
            Ok(())
        })
    }

    fn set_style_by_range(
        ruby: &Ruby,
        rb_self: &Self,
        range: String,
        style: &RbStyle,
    ) -> Result<(), Error> {
        let cloned = style.owner.clone_style(ruby)?;
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.set_style_by_range(&range, &cloned);
            Ok(())
        })
    }

    fn copy_cell_styling(
        ruby: &Ruby,
        rb_self: &Self,
        source: Value,
        target: Value,
    ) -> Result<(), Error> {
        let src = parse_coord_value(ruby, source)?;
        let dst = parse_coord_value(ruby, target)?;
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.copy_cell_styling(src, dst);
            Ok(())
        })
    }

    fn copy_row_styling(ruby: &Ruby, rb_self: &Self, args: &[Value]) -> Result<(), Error> {
        let scanned = scan_args::<(u32, u32), (Option<u32>, Option<u32>), (), (), (), ()>(args)?;
        let (src, dst) = scanned.required;
        let (start_col, end_col) = scanned.optional;
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.copy_row_styling(src, dst, start_col, end_col);
            Ok(())
        })
    }

    fn copy_col_styling(ruby: &Ruby, rb_self: &Self, args: &[Value]) -> Result<(), Error> {
        let scanned =
            scan_args::<(Value, Value), (Option<u32>, Option<u32>), (), (), (), ()>(args)?;
        let (src_val, dst_val) = scanned.required;
        let src = parse_col_value(ruby, src_val)?;
        let dst = parse_col_value(ruby, dst_val)?;
        let (start_row, end_row) = scanned.optional;
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.copy_col_styling(src, dst, start_row, end_row);
            Ok(())
        })
    }

    fn merge_cells(ruby: &Ruby, rb_self: &Self) -> Result<Vec<String>, Error> {
        rb_self.sheet.with_sheet(ruby, |ws| {
            Ok(ws.merge_cells().iter().map(|r| r.range()).collect())
        })
    }

    fn add_merge_cells(ruby: &Ruby, rb_self: &Self, range: String) -> Result<(), Error> {
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.add_merge_cells(range);
            Ok(())
        })
    }

    fn remove_merge_cells(ruby: &Ruby, rb_self: &Self, range: String) -> Result<bool, Error> {
        let target = range.trim().to_ascii_uppercase();
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            let before = ws.merge_cells().len();
            ws.merge_cells_mut()
                .retain(|r| r.range().to_ascii_uppercase() != target);
            Ok(ws.merge_cells().len() < before)
        })
    }

    fn auto_filter(ruby: &Ruby, rb_self: &Self) -> Result<Option<String>, Error> {
        rb_self.sheet.with_sheet(ruby, |ws| {
            Ok(ws.auto_filter().map(|af| af.range().range()))
        })
    }

    fn set_auto_filter(ruby: &Ruby, rb_self: &Self, range: String) -> Result<(), Error> {
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.set_auto_filter(range);
            Ok(())
        })
    }

    fn remove_auto_filter(ruby: &Ruby, rb_self: &Self) -> Result<(), Error> {
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.remove_auto_filter();
            Ok(())
        })
    }

    fn row_dimension(ruby: &Ruby, rb_self: &Self, row_num: u32) -> Result<RbRow, Error> {
        if row_num < 1 {
            return Err(umya_err(ruby, "Row index must be >= 1"));
        }
        Ok(RbRow::new(rb_self.sheet.clone(), row_num))
    }

    fn column_dimension(ruby: &Ruby, rb_self: &Self, col_val: Value) -> Result<RbColumn, Error> {
        let col_num = parse_col_value(ruby, col_val)?;
        Ok(RbColumn::new(rb_self.sheet.clone(), col_num))
    }

    fn calculation_auto_width(ruby: &Ruby, rb_self: &Self) -> Result<(), Error> {
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.calculation_auto_width();
            Ok(())
        })
    }

    fn insert_new_row(ruby: &Ruby, rb_self: &Self, args: &[Value]) -> Result<(), Error> {
        let scanned = scan_args::<(u32,), (Option<u32>,), (), (), (), ()>(args)?;
        let (row_index,) = scanned.required;
        let (num_rows,) = scanned.optional;
        let count = num_rows.unwrap_or(1);
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.insert_new_row(row_index, count);
            Ok(())
        })
    }

    fn insert_new_column(ruby: &Ruby, rb_self: &Self, args: &[Value]) -> Result<(), Error> {
        let scanned = scan_args::<(Value,), (Option<u32>,), (), (), (), ()>(args)?;
        let (col_val,) = scanned.required;
        let col_num = parse_col_value(ruby, col_val)?;
        let (num_cols,) = scanned.optional;
        let count = num_cols.unwrap_or(1);
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.insert_new_column_by_index(col_num, count);
            Ok(())
        })
    }

    fn remove_row(ruby: &Ruby, rb_self: &Self, args: &[Value]) -> Result<(), Error> {
        let scanned = scan_args::<(u32,), (Option<u32>,), (), (), (), ()>(args)?;
        let (row_index,) = scanned.required;
        let (num_rows,) = scanned.optional;
        let count = num_rows.unwrap_or(1);
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.remove_row(row_index, count);
            Ok(())
        })
    }

    fn remove_column(ruby: &Ruby, rb_self: &Self, args: &[Value]) -> Result<(), Error> {
        let scanned = scan_args::<(Value,), (Option<u32>,), (), (), (), ()>(args)?;
        let (col_val,) = scanned.required;
        let col_num = parse_col_value(ruby, col_val)?;
        let (num_cols,) = scanned.optional;
        let count = num_cols.unwrap_or(1);
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.remove_column_by_index(col_num, count);
            Ok(())
        })
    }

    fn move_range(
        ruby: &Ruby,
        rb_self: &Self,
        range: String,
        row_offset: i32,
        col_offset: i32,
    ) -> Result<(), Error> {
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.move_range(&range, row_offset, col_offset);
            Ok(())
        })
    }

    fn copy_range(
        ruby: &Ruby,
        rb_self: &Self,
        range: String,
        row_offset: i32,
        col_offset: i32,
    ) -> Result<(), Error> {
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.copy_range(&range, row_offset, col_offset);
            Ok(())
        })
    }

    fn cleanup(ruby: &Ruby, rb_self: &Self) -> Result<(), Error> {
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.cleanup();
            Ok(())
        })
    }

    fn has_comments(ruby: &Ruby, rb_self: &Self) -> Result<bool, Error> {
        rb_self.sheet.with_sheet(ruby, |ws| Ok(ws.has_comments()))
    }

    fn comments(ruby: &Ruby, rb_self: &Self) -> Result<RArray, Error> {
        rb_self.sheet.with_sheet(ruby, |ws| {
            let arr = ruby.ary_new();
            for c in ws.comments() {
                let h = ruby.hash_new();
                let coord = coordinate_from_index(c.coordinate().col_num(), c.coordinate().row_num());
                h.aset(ruby.to_symbol("coordinate"), coord)?;
                h.aset(ruby.to_symbol("author"), c.author())?;
                let comment_text = if let Some(t) = c.text().text() {
                    t.value().to_string()
                } else if let Some(rt) = c.text().rich_text() {
                    rt.text().into_owned()
                } else {
                    String::new()
                };
                h.aset(ruby.to_symbol("text"), comment_text)?;
                arr.push(h)?;
            }
            Ok(arr)
        })
    }

    fn add_comment(ruby: &Ruby, rb_self: &Self, args: &[Value]) -> Result<(), Error> {
        let scanned = scan_args::<(Value, String), (Option<String>,), (), (), (), ()>(args)?;
        let (coord_val, text) = scanned.required;
        let (author_opt,) = scanned.optional;
        let coord = parse_coord_value(ruby, coord_val)?;
        let author = author_opt.unwrap_or_default();
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            let mut comment = Comment::default();
            comment.new_comment(coord);
            comment.set_text_string(text);
            if !author.is_empty() {
                comment.set_author(author);
            }
            ws.add_comments(comment);
            Ok(())
        })
    }

    fn add_image(
        ruby: &Ruby,
        rb_self: &Self,
        path_str: String,
        coord_val: Value,
    ) -> Result<(), Error> {
        let coord = parse_coord_value(ruby, coord_val)?;
        let path = Path::new(&path_str);
        let bytes = fs::read(path)
            .map_err(|e| umya_err(ruby, format!("Failed to read image {path_str:?}: {e}")))?;
        let size = imagesize::blob_size(&bytes)
            .map_err(|e| umya_err(ruby, format!("Invalid image {path_str:?}: {e}")))?;
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("image.png")
            .to_string();

        let mut marker = MarkerType::default();
        marker.set_col(coord.0 - 1);
        marker.set_row(coord.1 - 1);

        let mut image = Image::default();
        image.new_image_with_dimensions(
            size.height as u32,
            size.width as u32,
            &file_name,
            bytes,
            marker,
        );

        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.add_image(image);
            Ok(())
        })
    }

    fn add_image_bytes(
        ruby: &Ruby,
        rb_self: &Self,
        bytes_val: RString,
        coord_val: Value,
        file_name: String,
    ) -> Result<(), Error> {
        let coord = parse_coord_value(ruby, coord_val)?;
        let bytes = unsafe { bytes_val.as_slice() }.to_vec();
        let size = imagesize::blob_size(&bytes)
            .map_err(|e| umya_err(ruby, format!("Invalid image bytes: {e}")))?;

        let mut marker = MarkerType::default();
        marker.set_col(coord.0 - 1);
        marker.set_row(coord.1 - 1);

        let mut image = Image::default();
        image.new_image_with_dimensions(
            size.height as u32,
            size.width as u32,
            &file_name,
            bytes,
            marker,
        );

        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.add_image(image);
            Ok(())
        })
    }

    fn images(ruby: &Ruby, rb_self: &Self) -> Result<RArray, Error> {
        rb_self.sheet.with_sheet(ruby, |ws| {
            let arr = ruby.ary_new();
            for img in ws.image_collection() {
                let h = ruby.hash_new();
                h.aset(ruby.to_symbol("coordinate"), img.coordinate())?;
                h.aset(ruby.to_symbol("col"), img.col() + 1)?;
                h.aset(ruby.to_symbol("row"), img.row() + 1)?;
                h.aset(ruby.to_symbol("name"), img.image_name())?;
                h.aset(ruby.to_symbol("data"), ruby.str_from_slice(img.image_data()))?;
                h.aset(ruby.to_symbol("base64"), img.image_data_base64())?;
                arr.push(h)?;
            }
            Ok(arr)
        })
    }

    fn show_grid_lines(ruby: &Ruby, rb_self: &Self) -> Result<bool, Error> {
        rb_self.sheet.with_sheet(ruby, |ws| {
            Ok(ws
                .sheets_views()
                .sheet_view_list()
                .first()
                .map(|sv| sv.show_grid_lines())
                .unwrap_or(true))
        })
    }

    fn set_show_grid_lines(ruby: &Ruby, rb_self: &Self, val: bool) -> Result<(), Error> {
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            let list = ws.sheet_views_mut().sheet_view_list_mut();
            if list.is_empty() {
                let mut sv = SheetView::default();
                sv.set_workbook_view_id(0);
                list.push(sv);
            }
            list[0].set_show_grid_lines(val);
            Ok(())
        })
    }

    fn zoom_scale(ruby: &Ruby, rb_self: &Self) -> Result<u32, Error> {
        rb_self.sheet.with_sheet(ruby, |ws| {
            Ok(ws
                .sheets_views()
                .sheet_view_list()
                .first()
                .map(|sv| sv.zoom_scale())
                .unwrap_or(100))
        })
    }

    fn set_zoom_scale(ruby: &Ruby, rb_self: &Self, val: u32) -> Result<(), Error> {
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            let list = ws.sheet_views_mut().sheet_view_list_mut();
            if list.is_empty() {
                let mut sv = SheetView::default();
                sv.set_workbook_view_id(0);
                list.push(sv);
            }
            list[0].set_zoom_scale(val);
            Ok(())
        })
    }

    fn freeze_panes(ruby: &Ruby, rb_self: &Self, args: &[Value]) -> Result<(), Error> {
        let (col, row) = parse_coord_args(ruby, args)?;
        let h_split = (col - 1) as f64;
        let v_split = (row - 1) as f64;
        let top_left = coordinate_from_index(col, row);
        let active_pane = match (col > 1, row > 1) {
            (true, true) => PaneValues::BottomRight,
            (false, true) => PaneValues::BottomLeft,
            (true, false) => PaneValues::TopRight,
            (false, false) => PaneValues::TopLeft,
        };

        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            let list = ws.sheet_views_mut().sheet_view_list_mut();
            if list.is_empty() {
                let mut sv = SheetView::default();
                sv.set_workbook_view_id(0);
                list.push(sv);
            }
            let mut pane = Pane::default();
            pane.set_state(PaneStateValues::Frozen);
            pane.set_horizontal_split(h_split);
            pane.set_vertical_split(v_split);
            pane.top_left_cell_mut().set_coordinate(top_left);
            pane.set_active_pane(active_pane);
            list[0].set_pane(pane);
            Ok(())
        })
    }

    fn page_setup(&self) -> RbPageSetup {
        RbPageSetup {
            sheet: self.sheet.clone(),
        }
    }

    fn page_margins(&self) -> RbPageMargins {
        RbPageMargins {
            sheet: self.sheet.clone(),
        }
    }

    fn add_defined_name(
        ruby: &Ruby,
        rb_self: &Self,
        name: String,
        address: String,
    ) -> Result<(), Error> {
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.add_defined_name(name, address)
                .map_err(|e| umya_err(ruby, e.to_string()))
        })
    }

    fn defined_names(ruby: &Ruby, rb_self: &Self) -> Result<RArray, Error> {
        rb_self.sheet.with_sheet(ruby, |ws| {
            let arr = ruby.ary_new();
            for dn in ws.defined_names() {
                arr.push(defined_name_to_hash(ruby, dn)?)?;
            }
            Ok(arr)
        })
    }

    fn add_table(ruby: &Ruby, rb_self: &Self, args: &[Value]) -> Result<(), Error> {
        let scanned = scan_args::<(String, String), (Option<String>,), (), (), (), ()>(args)?;
        let (name, range) = scanned.required;
        let (display_name_opt,) = scanned.optional;
        let parts: Vec<&str> = range.split(':').collect();
        if parts.len() != 2 {
            return Err(umya_err(
                ruby,
                format!("Table range must be in 'A1:D10' format, got {range:?}"),
            ));
        }
        let start = parse_coord_value(ruby, ruby.str_new(parts[0]).as_value())?;
        let end = parse_coord_value(ruby, ruby.str_new(parts[1]).as_value())?;
        let mut table = Table::new(&name, (start, end));
        if let Some(dn) = display_name_opt {
            table.set_display_name(&dn);
        }
        if !table.is_ok() {
            return Err(umya_err(ruby, "Invalid table definition"));
        }
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.add_table(table);
            Ok(())
        })
    }

    fn tables(ruby: &Ruby, rb_self: &Self) -> Result<RArray, Error> {
        rb_self.sheet.with_sheet(ruby, |ws| {
            let arr = ruby.ary_new();
            for t in ws.tables() {
                let h = ruby.hash_new();
                let (beg, end) = t.area();
                let beg_s = coordinate_from_index(beg.col_num(), beg.row_num());
                let end_s = coordinate_from_index(end.col_num(), end.row_num());
                h.aset(ruby.to_symbol("name"), t.name())?;
                h.aset(ruby.to_symbol("display_name"), t.display_name())?;
                h.aset(ruby.to_symbol("range"), format!("{beg_s}:{end_s}"))?;
                arr.push(h)?;
            }
            Ok(arr)
        })
    }

    fn protected(ruby: &Ruby, rb_self: &Self) -> Result<bool, Error> {
        rb_self
            .sheet
            .with_sheet(ruby, |ws| Ok(ws.sheet_protection().is_some()))
    }

    fn protect(ruby: &Ruby, rb_self: &Self, args: &[Value]) -> Result<(), Error> {
        let scanned = scan_args::<(), (Option<String>,), (), (), (), ()>(args)?;
        let (password_opt,) = scanned.optional;
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            let prot = ws.sheet_protection_mut();
            prot.set_sheet(true);
            if let Some(pw) = password_opt {
                prot.set_password(&pw);
            }
            Ok(())
        })
    }

    fn unprotect(ruby: &Ruby, rb_self: &Self) -> Result<(), Error> {
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.remove_sheet_protection();
            Ok(())
        })
    }

    fn inspect(ruby: &Ruby, rb_self: &Self) -> Result<String, Error> {
        let name = Self::name(ruby, rb_self).unwrap_or_else(|_| "<removed>".to_string());
        Ok(format!("#<UmyaSpreadsheet::Worksheet {name:?}>"))
    }
}

pub fn define(ruby: &Ruby, module: &RModule) -> Result<(), Error> {
    let cls = module.define_class("Worksheet", ruby.class_object())?;
    cls.define_method("name", method!(RbWorksheet::name, 0))?;
    cls.define_method("name=", method!(RbWorksheet::set_name, 1))?;
    cls.define_method("set_name", method!(RbWorksheet::set_name, 1))?;
    cls.define_method("sheet_id", method!(RbWorksheet::sheet_id, 0))?;
    cls.define_method("state", method!(RbWorksheet::state, 0))?;
    cls.define_method("state=", method!(RbWorksheet::set_state, 1))?;
    cls.define_method("active_cell", method!(RbWorksheet::active_cell, 0))?;
    cls.define_method("active_cell=", method!(RbWorksheet::set_active_cell, 1))?;
    cls.define_method("code_name", method!(RbWorksheet::code_name, 0))?;
    cls.define_method("code_name=", method!(RbWorksheet::set_code_name, 1))?;
    cls.define_method("tab_color", method!(RbWorksheet::tab_color, 0))?;
    cls.define_method("tab_color=", method!(RbWorksheet::set_tab_color, 1))?;
    cls.define_method("remove_tab_color", method!(RbWorksheet::remove_tab_color, 0))?;
    cls.define_method("highest_column", method!(RbWorksheet::highest_column, 0))?;
    cls.define_method("highest_row", method!(RbWorksheet::highest_row, 0))?;
    cls.define_method(
        "highest_column_and_row",
        method!(RbWorksheet::highest_column_and_row, 0),
    )?;
    cls.define_method(
        "calculate_worksheet_dimension",
        method!(RbWorksheet::calculate_worksheet_dimension, 0),
    )?;
    cls.define_method("dimension", method!(RbWorksheet::calculate_worksheet_dimension, 0))?;
    cls.define_method("has_sheet_data?", method!(RbWorksheet::has_sheet_data, 0))?;
    cls.define_method("has_cell?", method!(RbWorksheet::has_cell, -1))?;
    cls.define_method("cell", method!(RbWorksheet::cell, -1))?;
    cls.define_method("value", method!(RbWorksheet::value, -1))?;
    cls.define_method("value_number", method!(RbWorksheet::value_number, -1))?;
    cls.define_method("formatted_value", method!(RbWorksheet::formatted_value, -1))?;
    cls.define_method("typed_value", method!(RbWorksheet::typed_value, -1))?;
    cls.define_method("[]", method!(RbWorksheet::typed_value, -1))?;
    cls.define_method("[]=", method!(RbWorksheet::aset, -1))?;
    cls.define_method("set_value", method!(RbWorksheet::set_value, 2))?;
    cls.define_method("set_value_string", method!(RbWorksheet::set_value_string, 2))?;
    cls.define_method("set_value_number", method!(RbWorksheet::set_value_number, 2))?;
    cls.define_method("set_value_bool", method!(RbWorksheet::set_value_bool, 2))?;
    cls.define_method("set_formula", method!(RbWorksheet::set_formula, 2))?;
    cls.define_method("remove_cell", method!(RbWorksheet::remove_cell, -1))?;
    cls.define_method("cells", method!(RbWorksheet::cells, 0))?;
    cls.define_method("row_cells", method!(RbWorksheet::row_cells, 1))?;
    cls.define_method("column_cells", method!(RbWorksheet::column_cells, 1))?;
    cls.define_method(
        "cell_values_by_range",
        method!(RbWorksheet::cell_values_by_range, 1),
    )?;
    cls.define_method("style", method!(RbWorksheet::style, -1))?;
    cls.define_method("set_style", method!(RbWorksheet::set_style, 2))?;
    cls.define_method("set_style_by_range", method!(RbWorksheet::set_style_by_range, 2))?;
    cls.define_method("copy_cell_styling", method!(RbWorksheet::copy_cell_styling, 2))?;
    cls.define_method("copy_row_styling", method!(RbWorksheet::copy_row_styling, -1))?;
    cls.define_method("copy_col_styling", method!(RbWorksheet::copy_col_styling, -1))?;
    cls.define_method("merge_cells", method!(RbWorksheet::merge_cells, 0))?;
    cls.define_method("add_merge_cells", method!(RbWorksheet::add_merge_cells, 1))?;
    cls.define_method(
        "remove_merge_cells",
        method!(RbWorksheet::remove_merge_cells, 1),
    )?;
    cls.define_method("auto_filter", method!(RbWorksheet::auto_filter, 0))?;
    cls.define_method("set_auto_filter", method!(RbWorksheet::set_auto_filter, 1))?;
    cls.define_method(
        "remove_auto_filter",
        method!(RbWorksheet::remove_auto_filter, 0),
    )?;
    cls.define_method("row_dimension", method!(RbWorksheet::row_dimension, 1))?;
    cls.define_method("column_dimension", method!(RbWorksheet::column_dimension, 1))?;
    cls.define_method(
        "calculation_auto_width",
        method!(RbWorksheet::calculation_auto_width, 0),
    )?;
    cls.define_method("insert_new_row", method!(RbWorksheet::insert_new_row, -1))?;
    cls.define_method(
        "insert_new_column",
        method!(RbWorksheet::insert_new_column, -1),
    )?;
    cls.define_method("remove_row", method!(RbWorksheet::remove_row, -1))?;
    cls.define_method("remove_column", method!(RbWorksheet::remove_column, -1))?;
    cls.define_method("move_range", method!(RbWorksheet::move_range, 3))?;
    cls.define_method("copy_range", method!(RbWorksheet::copy_range, 3))?;
    cls.define_method("cleanup", method!(RbWorksheet::cleanup, 0))?;
    cls.define_method("has_comments?", method!(RbWorksheet::has_comments, 0))?;
    cls.define_method("comments", method!(RbWorksheet::comments, 0))?;
    cls.define_method("add_comment", method!(RbWorksheet::add_comment, -1))?;
    cls.define_method("add_image", method!(RbWorksheet::add_image, 2))?;
    cls.define_method("add_image_bytes", method!(RbWorksheet::add_image_bytes, 3))?;
    cls.define_method("images", method!(RbWorksheet::images, 0))?;
    cls.define_method("show_grid_lines?", method!(RbWorksheet::show_grid_lines, 0))?;
    cls.define_method("show_grid_lines", method!(RbWorksheet::show_grid_lines, 0))?;
    cls.define_method(
        "show_grid_lines=",
        method!(RbWorksheet::set_show_grid_lines, 1),
    )?;
    cls.define_method("zoom_scale", method!(RbWorksheet::zoom_scale, 0))?;
    cls.define_method("zoom_scale=", method!(RbWorksheet::set_zoom_scale, 1))?;
    cls.define_method("freeze_panes", method!(RbWorksheet::freeze_panes, -1))?;
    cls.define_method("page_setup", method!(RbWorksheet::page_setup, 0))?;
    cls.define_method("page_margins", method!(RbWorksheet::page_margins, 0))?;
    cls.define_method("add_defined_name", method!(RbWorksheet::add_defined_name, 2))?;
    cls.define_method("defined_names", method!(RbWorksheet::defined_names, 0))?;
    cls.define_method("add_table", method!(RbWorksheet::add_table, -1))?;
    cls.define_method("tables", method!(RbWorksheet::tables, 0))?;
    cls.define_method("protected?", method!(RbWorksheet::protected, 0))?;
    cls.define_method("protect", method!(RbWorksheet::protect, -1))?;
    cls.define_method("unprotect", method!(RbWorksheet::unprotect, 0))?;
    cls.define_method("inspect", method!(RbWorksheet::inspect, 0))?;

    Ok(())
}
