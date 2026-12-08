use std::borrow::Cow;
use std::sync::{Arc, Mutex, MutexGuard};

use magnus::{
    prelude::*, value::ReprValue, Error, ExceptionClass, RArray, RHash, RModule, Ruby, Symbol,
    TryConvert, Value,
};
use umya_spreadsheet::{
    helper::coordinate::{column_index_from_string, index_from_coordinate},
    BorderStyleValues, CellRawValue, Color, CsvEncodeValues, DefinedName,
    HorizontalAlignmentValues, OrientationValues, PatternValues, SheetStateValues,
    UnderlineValues, VerticalAlignmentValues, Workbook, Worksheet, XlsxError,
};

pub type WorkbookHandle = Arc<Mutex<WorkbookInner>>;

pub struct WorkbookInner {
    pub wb: Workbook,
    pub sheet_ids: Vec<u64>,
    pub next_id: u64,
}

impl WorkbookInner {
    pub fn new(wb: Workbook) -> Self {
        let count = wb.sheet_count();
        let sheet_ids = (1..=count as u64).collect();
        Self {
            wb,
            sheet_ids,
            next_id: count as u64 + 1,
        }
    }

    pub fn push_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.sheet_ids.push(id);
        id
    }

    pub fn index_for_id(&self, id: u64) -> Option<usize> {
        self.sheet_ids.iter().position(|&sid| sid == id)
    }

    pub fn id_for_index(&self, index: usize) -> Option<u64> {
        self.sheet_ids.get(index).copied()
    }
}

#[derive(Clone)]
pub struct SheetRef {
    pub wb: WorkbookHandle,
    pub id: u64,
}

impl SheetRef {
    pub fn with_sheet<R>(
        &self,
        ruby: &Ruby,
        f: impl FnOnce(&Worksheet) -> Result<R, Error>,
    ) -> Result<R, Error> {
        self.with_sheet_mut(ruby, |sheet| f(sheet))
    }

    // Lazily read sheets are deserialized inside sheet_mut, so panics from the reader can surface here too.
    pub fn with_sheet_mut<R>(
        &self,
        ruby: &Ruby,
        f: impl FnOnce(&mut Worksheet) -> Result<R, Error>,
    ) -> Result<R, Error> {
        let mut guard = lock_wb(ruby, &self.wb)?;
        let idx = guard
            .index_for_id(self.id)
            .ok_or_else(|| umya_err(ruby, "Worksheet no longer exists in workbook"))?;
        catch_panic(ruby, || {
            let sheet = guard
                .wb
                .sheet_mut(idx)
                .map_err(|e| xlsx_err(ruby, e))?;
            f(sheet)
        })
    }
}

// Workbook::sheet_mut deserializes a lazily read sheet, which can panic on a malformed file.
pub fn sheet_mut_checked<'a>(
    ruby: &Ruby,
    wb: &'a mut Workbook,
    idx: usize,
) -> Result<&'a mut Worksheet, Error> {
    catch_panic(ruby, || wb.sheet_mut(idx).map_err(|e| xlsx_err(ruby, e)))
}

// Converts a panic raised inside umya-spreadsheet (e.g. on a malformed file) into UmyaSpreadsheet::Error
// so that callers can rescue it as a StandardError instead of getting a fatal error.
pub fn catch_panic<R>(ruby: &Ruby, f: impl FnOnce() -> Result<R, Error>) -> Result<R, Error> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(result) => result,
        Err(payload) => {
            let detail = payload
                .downcast_ref::<&str>()
                .map(|s| (*s).to_string())
                .or_else(|| payload.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "unknown panic".to_string());
            Err(umya_err(
                ruby,
                format!("Failed to process the spreadsheet: {detail}"),
            ))
        }
    }
}

#[derive(Clone)]
pub enum StyleOwner {
    Owned(Arc<Mutex<umya_spreadsheet::Style>>),
    Cell {
        sheet: SheetRef,
        coord: (u32, u32),
    },
    Row {
        sheet: SheetRef,
        row: u32,
    },
    Column {
        sheet: SheetRef,
        col: u32,
    },
}

impl StyleOwner {
    pub fn with_style<R>(
        &self,
        ruby: &Ruby,
        f: impl FnOnce(&umya_spreadsheet::Style) -> Result<R, Error>,
    ) -> Result<R, Error> {
        match self {
            StyleOwner::Owned(arc) => {
                let guard = arc
                    .lock()
                    .map_err(|_| umya_err(ruby, "Failed to lock style"))?;
                f(&guard)
            }
            StyleOwner::Cell { sheet, coord } => sheet.with_sheet(ruby, |ws| {
                let style = ws.style(*coord);
                f(style)
            }),
            StyleOwner::Row { sheet, row } => sheet.with_sheet(ruby, |ws| {
                if let Some(r) = ws.row_dimension(*row) {
                    f(r.style())
                } else {
                    let default_style = umya_spreadsheet::Style::default();
                    f(&default_style)
                }
            }),
            StyleOwner::Column { sheet, col } => sheet.with_sheet(ruby, |ws| {
                if let Some(c) = ws.column_dimension_by_number(*col) {
                    f(c.style())
                } else {
                    let default_style = umya_spreadsheet::Style::default();
                    f(&default_style)
                }
            }),
        }
    }

    pub fn with_style_mut<R>(
        &self,
        ruby: &Ruby,
        f: impl FnOnce(&mut umya_spreadsheet::Style) -> Result<R, Error>,
    ) -> Result<R, Error> {
        match self {
            StyleOwner::Owned(arc) => {
                let mut guard = arc
                    .lock()
                    .map_err(|_| umya_err(ruby, "Failed to lock style"))?;
                f(&mut guard)
            }
            StyleOwner::Cell { sheet, coord } => sheet.with_sheet_mut(ruby, |ws| {
                let style = ws.style_mut(*coord);
                f(style)
            }),
            StyleOwner::Row { sheet, row } => sheet.with_sheet_mut(ruby, |ws| {
                let style = ws.row_dimension_mut(*row).style_mut();
                f(style)
            }),
            StyleOwner::Column { sheet, col } => sheet.with_sheet_mut(ruby, |ws| {
                let style = ws.column_dimension_by_number_mut(*col).style_mut();
                f(style)
            }),
        }
    }

    pub fn clone_style(&self, ruby: &Ruby) -> Result<umya_spreadsheet::Style, Error> {
        self.with_style(ruby, |s| Ok(s.clone()))
    }
}

pub fn lock_wb<'a>(
    ruby: &Ruby,
    handle: &'a WorkbookHandle,
) -> Result<MutexGuard<'a, WorkbookInner>, Error> {
    handle
        .lock()
        .map_err(|_| umya_err(ruby, "Workbook mutex is poisoned"))
}

pub fn error_class(ruby: &Ruby) -> ExceptionClass {
    ruby.class_object()
        .const_get::<_, RModule>("UmyaSpreadsheet")
        .and_then(|m| m.const_get::<_, ExceptionClass>("Error"))
        .unwrap_or_else(|_| ruby.exception_runtime_error())
}

pub fn umya_err(ruby: &Ruby, msg: impl Into<Cow<'static, str>>) -> Error {
    Error::new(error_class(ruby), msg)
}

pub fn xlsx_err(ruby: &Ruby, err: XlsxError) -> Error {
    umya_err(ruby, err.to_string())
}

pub fn parse_coord_value(ruby: &Ruby, val: Value) -> Result<(u32, u32), Error> {
    if let Ok(s) = String::try_convert(val) {
        let upper = s.trim().to_ascii_uppercase();
        let (col, row, _, _) = index_from_coordinate(&upper);
        match (col, row) {
            (Some(c), Some(r)) if c >= 1 && r >= 1 => Ok((c, r)),
            _ => Err(umya_err(ruby, format!("Invalid cell coordinate: {s:?}"))),
        }
    } else if let Ok(arr) = RArray::try_convert(val) {
        if arr.len() != 2 {
            return Err(umya_err(
                ruby,
                "Coordinate array must have 2 elements: [col, row]",
            ));
        }
        let col = u32::try_convert(arr.entry(0)?)?;
        let row = u32::try_convert(arr.entry(1)?)?;
        if col < 1 || row < 1 {
            return Err(umya_err(
                ruby,
                "Column and row indices must be 1-based (>= 1)",
            ));
        }
        Ok((col, row))
    } else {
        Err(umya_err(
            ruby,
            "Coordinate must be a String (e.g. 'A1') or [col, row]",
        ))
    }
}

pub fn parse_coord_args(ruby: &Ruby, args: &[Value]) -> Result<(u32, u32), Error> {
    match args.len() {
        1 => parse_coord_value(ruby, args[0]),
        2 => {
            let col = parse_col_value(ruby, args[0])?;
            let row = u32::try_convert(args[1])?;
            if row < 1 {
                return Err(umya_err(ruby, "Row index must be >= 1"));
            }
            Ok((col, row))
        }
        _ => Err(Error::new(
            ruby.exception_arg_error(),
            format!("wrong number of arguments (given {}, expected 1..2)", args.len()),
        )),
    }
}

pub fn parse_col_value(ruby: &Ruby, val: Value) -> Result<u32, Error> {
    if let Ok(col) = u32::try_convert(val) {
        if col < 1 {
            return Err(umya_err(ruby, "Column index must be >= 1"));
        }
        Ok(col)
    } else if let Ok(s) = String::try_convert(val) {
        let trimmed = s.trim();
        if trimmed.is_empty() || !trimmed.chars().all(|c| c.is_ascii_alphabetic()) {
            return Err(umya_err(ruby, format!("Invalid column name: {s:?}")));
        }
        if trimmed.len() > 3 {
            return Err(umya_err(ruby, format!("Column name too long: {s:?}")));
        }
        let idx = column_index_from_string(&trimmed.to_ascii_uppercase());
        if idx < 1 {
            return Err(umya_err(ruby, format!("Invalid column name: {s:?}")));
        }
        Ok(idx)
    } else {
        Err(umya_err(
            ruby,
            "Column must be an Integer (>= 1) or String (e.g. 'A')",
        ))
    }
}

pub fn parse_sheet_index(
    ruby: &Ruby,
    inner: &WorkbookInner,
    val: Value,
) -> Result<usize, Error> {
    let count = inner.wb.sheet_count();
    if let Ok(idx) = isize::try_convert(val) {
        let resolved = if idx < 0 {
            let abs = (-idx) as usize;
            if abs > count {
                return Err(umya_err(ruby, format!("Sheet index out of range: {idx}")));
            }
            count - abs
        } else {
            idx as usize
        };
        if resolved >= count {
            return Err(umya_err(ruby, format!("Sheet index out of range: {idx}")));
        }
        Ok(resolved)
    } else if let Ok(name) = String::try_convert(val) {
        inner
            .wb
            .sheet_collection_no_check()
            .iter()
            .position(|s| s.name() == name)
            .ok_or_else(|| umya_err(ruby, format!("Worksheet not found: {name:?}")))
    } else {
        Err(umya_err(
            ruby,
            "Sheet selector must be an Integer index or String name",
        ))
    }
}

pub fn validate_hex_color(ruby: &Ruby, hex: &str) -> Result<String, Error> {
    Color::hex_to_argb8(hex)
        .map(Color::argb8_to_hex)
        .ok_or_else(|| umya_err(ruby, format!("Invalid hex color: {hex:?}")))
}

pub fn value_to_key(val: Value) -> Result<String, Error> {
    if let Some(sym) = Symbol::from_value(val) {
        Ok(sym.name()?.to_string())
    } else {
        String::try_convert(val)
    }
}

fn norm_key(s: &str) -> String {
    s.trim()
        .chars()
        .filter(|c| *c != '_' && *c != '-' && *c != ' ')
        .flat_map(|c| c.to_lowercase())
        .collect()
}

pub fn parse_border_style(ruby: &Ruby, val: Value) -> Result<BorderStyleValues, Error> {
    let raw = value_to_key(val)?;
    match norm_key(&raw).as_str() {
        "none" => Ok(BorderStyleValues::None),
        "thin" => Ok(BorderStyleValues::Thin),
        "medium" => Ok(BorderStyleValues::Medium),
        "thick" => Ok(BorderStyleValues::Thick),
        "double" => Ok(BorderStyleValues::Double),
        "dotted" => Ok(BorderStyleValues::Dotted),
        "dashed" => Ok(BorderStyleValues::Dashed),
        "hair" => Ok(BorderStyleValues::Hair),
        "dashdot" => Ok(BorderStyleValues::DashDot),
        "dashdotdot" => Ok(BorderStyleValues::DashDotDot),
        "mediumdashdot" => Ok(BorderStyleValues::MediumDashDot),
        "mediumdashdotdot" => Ok(BorderStyleValues::MediumDashDotDot),
        "mediumdashed" => Ok(BorderStyleValues::MediumDashed),
        "slantdashdot" => Ok(BorderStyleValues::SlantDashDot),
        _ => Err(umya_err(ruby, format!("Unknown border style: {raw:?}"))),
    }
}

pub fn border_style_to_str(v: &BorderStyleValues) -> &'static str {
    match v {
        BorderStyleValues::DashDot => "dashDot",
        BorderStyleValues::DashDotDot => "dashDotDot",
        BorderStyleValues::Dashed => "dashed",
        BorderStyleValues::Dotted => "dotted",
        BorderStyleValues::Double => "double",
        BorderStyleValues::Hair => "hair",
        BorderStyleValues::Medium => "medium",
        BorderStyleValues::MediumDashDot => "mediumDashDot",
        BorderStyleValues::MediumDashDotDot => "mediumDashDotDot",
        BorderStyleValues::MediumDashed => "mediumDashed",
        BorderStyleValues::None => "none",
        BorderStyleValues::SlantDashDot => "slantDashDot",
        BorderStyleValues::Thick => "thick",
        BorderStyleValues::Thin => "thin",
    }
}

pub fn parse_horizontal_align(ruby: &Ruby, val: Value) -> Result<HorizontalAlignmentValues, Error> {
    let raw = value_to_key(val)?;
    match norm_key(&raw).as_str() {
        "center" => Ok(HorizontalAlignmentValues::Center),
        "centercontinuous" => Ok(HorizontalAlignmentValues::CenterContinuous),
        "distributed" => Ok(HorizontalAlignmentValues::Distributed),
        "fill" => Ok(HorizontalAlignmentValues::Fill),
        "general" => Ok(HorizontalAlignmentValues::General),
        "justify" => Ok(HorizontalAlignmentValues::Justify),
        "left" => Ok(HorizontalAlignmentValues::Left),
        "right" => Ok(HorizontalAlignmentValues::Right),
        _ => Err(umya_err(
            ruby,
            format!("Unknown horizontal alignment: {raw:?}"),
        )),
    }
}

pub fn horizontal_align_to_str(v: &HorizontalAlignmentValues) -> &'static str {
    match v {
        HorizontalAlignmentValues::Center => "center",
        HorizontalAlignmentValues::CenterContinuous => "centerContinuous",
        HorizontalAlignmentValues::Distributed => "distributed",
        HorizontalAlignmentValues::Fill => "fill",
        HorizontalAlignmentValues::General => "general",
        HorizontalAlignmentValues::Justify => "justify",
        HorizontalAlignmentValues::Left => "left",
        HorizontalAlignmentValues::Right => "right",
    }
}

pub fn parse_vertical_align(ruby: &Ruby, val: Value) -> Result<VerticalAlignmentValues, Error> {
    let raw = value_to_key(val)?;
    match norm_key(&raw).as_str() {
        "bottom" => Ok(VerticalAlignmentValues::Bottom),
        "center" => Ok(VerticalAlignmentValues::Center),
        "distributed" => Ok(VerticalAlignmentValues::Distributed),
        "justify" => Ok(VerticalAlignmentValues::Justify),
        "top" => Ok(VerticalAlignmentValues::Top),
        _ => Err(umya_err(
            ruby,
            format!("Unknown vertical alignment: {raw:?}"),
        )),
    }
}

pub fn vertical_align_to_str(v: &VerticalAlignmentValues) -> &'static str {
    match v {
        VerticalAlignmentValues::Bottom => "bottom",
        VerticalAlignmentValues::Center => "center",
        VerticalAlignmentValues::Distributed => "distributed",
        VerticalAlignmentValues::Justify => "justify",
        VerticalAlignmentValues::Top => "top",
    }
}

pub fn parse_pattern_type(ruby: &Ruby, val: Value) -> Result<PatternValues, Error> {
    let raw = value_to_key(val)?;
    match norm_key(&raw).as_str() {
        "none" => Ok(PatternValues::None),
        "solid" => Ok(PatternValues::Solid),
        "darkdown" => Ok(PatternValues::DarkDown),
        "darkgray" => Ok(PatternValues::DarkGray),
        "darkgrid" => Ok(PatternValues::DarkGrid),
        "darkhorizontal" => Ok(PatternValues::DarkHorizontal),
        "darktrellis" => Ok(PatternValues::DarkTrellis),
        "darkup" => Ok(PatternValues::DarkUp),
        "darkvertical" => Ok(PatternValues::DarkVertical),
        "gray0625" => Ok(PatternValues::Gray0625),
        "gray125" => Ok(PatternValues::Gray125),
        "lightdown" => Ok(PatternValues::LightDown),
        "lightgray" => Ok(PatternValues::LightGray),
        "lightgrid" => Ok(PatternValues::LightGrid),
        "lighthorizontal" => Ok(PatternValues::LightHorizontal),
        "lighttrellis" => Ok(PatternValues::LightTrellis),
        "lightup" => Ok(PatternValues::LightUp),
        "lightvertical" => Ok(PatternValues::LightVertical),
        "mediumgray" => Ok(PatternValues::MediumGray),
        _ => Err(umya_err(ruby, format!("Unknown pattern type: {raw:?}"))),
    }
}

pub fn pattern_type_to_str(v: &PatternValues) -> &'static str {
    match v {
        PatternValues::DarkDown => "darkDown",
        PatternValues::DarkGray => "darkGray",
        PatternValues::DarkGrid => "darkGrid",
        PatternValues::DarkHorizontal => "darkHorizontal",
        PatternValues::DarkTrellis => "darkTrellis",
        PatternValues::DarkUp => "darkUp",
        PatternValues::DarkVertical => "darkVertical",
        PatternValues::Gray0625 => "gray0625",
        PatternValues::Gray125 => "gray125",
        PatternValues::LightDown => "lightDown",
        PatternValues::LightGray => "lightGray",
        PatternValues::LightGrid => "lightGrid",
        PatternValues::LightHorizontal => "lightHorizontal",
        PatternValues::LightTrellis => "lightTrellis",
        PatternValues::LightUp => "lightUp",
        PatternValues::LightVertical => "lightVertical",
        PatternValues::MediumGray => "mediumGray",
        PatternValues::None => "none",
        PatternValues::Solid => "solid",
    }
}

pub fn parse_underline(ruby: &Ruby, val: Value) -> Result<UnderlineValues, Error> {
    if val.is_kind_of(ruby.class_true_class()) {
        return Ok(UnderlineValues::Single);
    }
    if val.is_kind_of(ruby.class_false_class()) {
        return Ok(UnderlineValues::None);
    }
    let raw = value_to_key(val)?;
    match norm_key(&raw).as_str() {
        "none" => Ok(UnderlineValues::None),
        "single" => Ok(UnderlineValues::Single),
        "double" => Ok(UnderlineValues::Double),
        "singleaccounting" => Ok(UnderlineValues::SingleAccounting),
        "doubleaccounting" => Ok(UnderlineValues::DoubleAccounting),
        _ => Err(umya_err(ruby, format!("Unknown underline value: {raw:?}"))),
    }
}

pub fn parse_sheet_state(ruby: &Ruby, val: Value) -> Result<SheetStateValues, Error> {
    let raw = value_to_key(val)?;
    match norm_key(&raw).as_str() {
        "visible" => Ok(SheetStateValues::Visible),
        "hidden" => Ok(SheetStateValues::Hidden),
        "veryhidden" => Ok(SheetStateValues::VeryHidden),
        _ => Err(umya_err(ruby, format!("Unknown sheet state: {raw:?}"))),
    }
}

pub fn sheet_state_to_str(v: &SheetStateValues) -> &'static str {
    match v {
        SheetStateValues::Visible => "visible",
        SheetStateValues::Hidden => "hidden",
        SheetStateValues::VeryHidden => "veryHidden",
    }
}

pub fn parse_orientation(ruby: &Ruby, val: Value) -> Result<OrientationValues, Error> {
    let raw = value_to_key(val)?;
    match norm_key(&raw).as_str() {
        "default" => Ok(OrientationValues::Default),
        "landscape" => Ok(OrientationValues::Landscape),
        "portrait" => Ok(OrientationValues::Portrait),
        _ => Err(umya_err(ruby, format!("Unknown orientation: {raw:?}"))),
    }
}

pub fn orientation_to_str(v: &OrientationValues) -> &'static str {
    match v {
        OrientationValues::Default => "default",
        OrientationValues::Landscape => "landscape",
        OrientationValues::Portrait => "portrait",
    }
}

pub fn parse_csv_encoding(ruby: &Ruby, val: Value) -> Result<CsvEncodeValues, Error> {
    let raw = value_to_key(val)?;
    match norm_key(&raw).as_str() {
        "utf8" => Ok(CsvEncodeValues::Utf8),
        "shiftjis" | "sjis" => Ok(CsvEncodeValues::ShiftJis),
        "koi8u" => Ok(CsvEncodeValues::Koi8u),
        "koi8r" => Ok(CsvEncodeValues::Koi8r),
        "iso88598i" => Ok(CsvEncodeValues::Iso88598i),
        "gbk" => Ok(CsvEncodeValues::Gbk),
        "euckr" => Ok(CsvEncodeValues::EucKr),
        "big5" => Ok(CsvEncodeValues::Big5),
        "utf16le" => Ok(CsvEncodeValues::Utf16Le),
        "utf16be" => Ok(CsvEncodeValues::Utf16Be),
        _ => Err(umya_err(ruby, format!("Unknown CSV encoding: {raw:?}"))),
    }
}

pub fn cell_to_ruby_value(ruby: &Ruby, cell: &umya_spreadsheet::Cell) -> Result<Value, Error> {
    match cell.raw_value() {
        CellRawValue::Empty => Ok(ruby.qnil().as_value()),
        CellRawValue::String(s) => Ok(ruby.str_new(s).as_value()),
        CellRawValue::Lazy(s) => Ok(ruby.str_new(s).as_value()),
        CellRawValue::RichText(rt) => Ok(ruby.str_new(&rt.text()).as_value()),
        CellRawValue::Bool(b) => Ok(if *b {
            ruby.qtrue().as_value()
        } else {
            ruby.qfalse().as_value()
        }),
        CellRawValue::Numeric(n) => {
            const MAX_EXACT_INT: f64 = 9_007_199_254_740_992.0; // 2^53
            if n.is_finite() && n.fract() == 0.0 && n.abs() <= MAX_EXACT_INT {
                Ok(ruby.integer_from_i64(*n as i64).as_value())
            } else {
                Ok(ruby.float_from_f64(*n).as_value())
            }
        }
        CellRawValue::Error(_) => Ok(ruby.str_new(&cell.value()).as_value()),
    }
}

pub fn set_cell_ruby_value(
    ruby: &Ruby,
    cell: &mut umya_spreadsheet::Cell,
    val: Value,
) -> Result<(), Error> {
    if val.is_nil() {
        cell.set_blank();
        Ok(())
    } else if val.is_kind_of(ruby.class_true_class()) {
        cell.set_value_bool(true);
        Ok(())
    } else if val.is_kind_of(ruby.class_false_class()) {
        cell.set_value_bool(false);
        Ok(())
    } else if val.is_kind_of(ruby.class_integer()) || val.is_kind_of(ruby.class_float()) {
        let num = f64::try_convert(val)?;
        cell.set_value_number(num);
        Ok(())
    } else if val.is_kind_of(ruby.class_string()) {
        let s = String::try_convert(val)?;
        cell.set_value_string(s);
        Ok(())
    } else if val.is_kind_of(ruby.class_symbol()) {
        let sym = Symbol::from_value(val).unwrap();
        cell.set_value_string(sym.name()?.as_ref());
        Ok(())
    } else {
        Err(umya_err(
            ruby,
            "Unsupported cell value type (expected String, Numeric, true/false, Symbol, or nil)",
        ))
    }
}

pub fn defined_name_to_hash(ruby: &Ruby, dn: &DefinedName) -> Result<RHash, Error> {
    let h = ruby.hash_new();
    h.aset(ruby.to_symbol("name"), dn.name())?;
    h.aset(ruby.to_symbol("address"), dn.address())?;
    if dn.has_local_sheet_id() {
        h.aset(ruby.to_symbol("local_sheet_id"), dn.local_sheet_id())?;
    }
    Ok(h)
}
