use magnus::{
    method, prelude::*, scan_args::scan_args, Error, RArray, RHash, RModule, Ruby, TryConvert,
    Value,
};
use umya_spreadsheet::{
    helper::coordinate::coordinate_from_index, Cell, RichText, TextElement,
};

use crate::state::{
    cell_to_ruby_value, parse_underline, set_cell_ruby_value, umya_err, validate_hex_color,
    SheetRef, StyleOwner,
};
use crate::style::RbStyle;

#[derive(Clone)]
#[magnus::wrap(class = "UmyaSpreadsheet::Cell", free_immediately, size)]
pub struct RbCell {
    pub sheet: SheetRef,
    pub coord: (u32, u32),
}

impl RbCell {
    pub fn new(sheet: SheetRef, coord: (u32, u32)) -> Self {
        Self { sheet, coord }
    }

    fn with_existing_cell<R>(
        &self,
        ruby: &Ruby,
        default_val: R,
        f: impl FnOnce(&Cell) -> Result<R, Error>,
    ) -> Result<R, Error> {
        self.sheet.with_sheet(ruby, |ws| match ws.cell(self.coord) {
            Some(c) => f(c),
            None => Ok(default_val),
        })
    }

    fn with_cell_mut<R>(
        &self,
        ruby: &Ruby,
        f: impl FnOnce(&mut Cell) -> Result<R, Error>,
    ) -> Result<R, Error> {
        self.sheet.with_sheet_mut(ruby, |ws| {
            let c = ws.cell_mut(self.coord);
            f(c)
        })
    }

    fn coordinate(&self) -> String {
        coordinate_from_index(self.coord.0, self.coord.1)
    }

    fn col(&self) -> u32 {
        self.coord.0
    }

    fn row(&self) -> u32 {
        self.coord.1
    }

    fn value(ruby: &Ruby, rb_self: &Self) -> Result<String, Error> {
        rb_self.with_existing_cell(ruby, String::new(), |c| Ok(c.value().into_owned()))
    }

    fn typed_value(ruby: &Ruby, rb_self: &Self) -> Result<Value, Error> {
        rb_self.sheet.with_sheet(ruby, |ws| match ws.cell(rb_self.coord) {
            Some(c) => cell_to_ruby_value(ruby, c),
            None => Ok(ruby.qnil().as_value()),
        })
    }

    fn value_number(ruby: &Ruby, rb_self: &Self) -> Result<Option<f64>, Error> {
        rb_self.with_existing_cell(ruby, None, |c| Ok(c.value_number()))
    }

    fn formatted_value(ruby: &Ruby, rb_self: &Self) -> Result<String, Error> {
        rb_self.with_existing_cell(ruby, String::new(), |c| Ok(c.formatted_value()))
    }

    fn data_type(ruby: &Ruby, rb_self: &Self) -> Result<String, Error> {
        rb_self.with_existing_cell(ruby, String::new(), |c| Ok(c.data_type().to_string()))
    }

    fn set_typed_value(ruby: &Ruby, rb_self: &Self, val: Value) -> Result<(), Error> {
        rb_self.with_cell_mut(ruby, |c| set_cell_ruby_value(ruby, c, val))
    }

    fn set_value(ruby: &Ruby, rb_self: &Self, val: String) -> Result<(), Error> {
        rb_self.with_cell_mut(ruby, |c| {
            c.set_value(val);
            Ok(())
        })
    }

    fn set_value_string(ruby: &Ruby, rb_self: &Self, val: String) -> Result<(), Error> {
        rb_self.with_cell_mut(ruby, |c| {
            c.set_value_string(val);
            Ok(())
        })
    }

    fn set_value_number(ruby: &Ruby, rb_self: &Self, val: f64) -> Result<(), Error> {
        rb_self.with_cell_mut(ruby, |c| {
            c.set_value_number(val);
            Ok(())
        })
    }

    fn set_value_bool(ruby: &Ruby, rb_self: &Self, val: bool) -> Result<(), Error> {
        rb_self.with_cell_mut(ruby, |c| {
            c.set_value_bool(val);
            Ok(())
        })
    }

    fn set_blank(ruby: &Ruby, rb_self: &Self) -> Result<(), Error> {
        rb_self.with_cell_mut(ruby, |c| {
            c.set_blank();
            Ok(())
        })
    }

    fn set_error(ruby: &Ruby, rb_self: &Self, val: String) -> Result<(), Error> {
        rb_self.with_cell_mut(ruby, |c| {
            c.set_error(val);
            Ok(())
        })
    }

    fn is_formula(ruby: &Ruby, rb_self: &Self) -> Result<bool, Error> {
        rb_self.with_existing_cell(ruby, false, |c| Ok(c.is_formula()))
    }

    fn formula(ruby: &Ruby, rb_self: &Self) -> Result<String, Error> {
        rb_self.with_existing_cell(ruby, String::new(), |c| Ok(c.formula().to_string()))
    }

    fn set_formula(ruby: &Ruby, rb_self: &Self, formula: String) -> Result<(), Error> {
        rb_self.with_cell_mut(ruby, |c| {
            c.set_formula(formula);
            Ok(())
        })
    }

    fn remove_formula(ruby: &Ruby, rb_self: &Self) -> Result<(), Error> {
        rb_self.with_cell_mut(ruby, |c| {
            c.cell_value_mut().remove_formula();
            Ok(())
        })
    }

    fn set_formula_result_default(ruby: &Ruby, rb_self: &Self, val: String) -> Result<(), Error> {
        rb_self.with_cell_mut(ruby, |c| {
            c.set_formula_result_default(val);
            Ok(())
        })
    }

    fn set_formula_result_number(ruby: &Ruby, rb_self: &Self, val: f64) -> Result<(), Error> {
        rb_self.with_cell_mut(ruby, |c| {
            c.set_formula_result_number(val);
            Ok(())
        })
    }

    fn set_formula_result_bool(ruby: &Ruby, rb_self: &Self, val: bool) -> Result<(), Error> {
        rb_self.with_cell_mut(ruby, |c| {
            c.set_formula_result_bool(val);
            Ok(())
        })
    }

    fn set_formula_result_string(ruby: &Ruby, rb_self: &Self, val: String) -> Result<(), Error> {
        rb_self.with_cell_mut(ruby, |c| {
            c.set_formula_result_string(val);
            Ok(())
        })
    }

    fn set_formula_result_blank(ruby: &Ruby, rb_self: &Self) -> Result<(), Error> {
        rb_self.with_cell_mut(ruby, |c| {
            c.set_formula_result_blank();
            Ok(())
        })
    }

    fn is_empty(ruby: &Ruby, rb_self: &Self) -> Result<bool, Error> {
        rb_self.with_existing_cell(ruby, true, |c| Ok(c.cell_value().is_empty()))
    }

    fn is_error(ruby: &Ruby, rb_self: &Self) -> Result<bool, Error> {
        rb_self.with_existing_cell(ruby, false, |c| Ok(c.cell_value().is_error()))
    }

    fn set_rich_text(ruby: &Ruby, rb_self: &Self, runs: RArray) -> Result<(), Error> {
        let mut rich_text = RichText::default();
        for item in runs.into_iter() {
            let hash = RHash::try_convert(item)?;
            let text_val = hash
                .get(ruby.to_symbol("text"))
                .or_else(|| hash.get("text"))
                .ok_or_else(|| umya_err(ruby, "Rich text run hash must include :text"))?;
            let text = String::try_convert(text_val)?;
            let mut elem = TextElement::default();
            elem.set_text(text);

            let has_font_opts = ["bold", "italic", "size", "name", "color", "underline", "strikethrough"]
                .iter()
                .any(|k| hash.get(ruby.to_symbol(k)).is_some() || hash.get(*k).is_some());

            if has_font_opts {
                let font = elem.run_properties_mut();
                if let Some(v) = hash.get(ruby.to_symbol("bold")).or_else(|| hash.get("bold")) {
                    font.set_bold(bool::try_convert(v)?);
                }
                if let Some(v) = hash.get(ruby.to_symbol("italic")).or_else(|| hash.get("italic")) {
                    font.set_italic(bool::try_convert(v)?);
                }
                if let Some(v) = hash
                    .get(ruby.to_symbol("strikethrough"))
                    .or_else(|| hash.get("strikethrough"))
                {
                    font.set_strikethrough(bool::try_convert(v)?);
                }
                if let Some(v) = hash.get(ruby.to_symbol("size")).or_else(|| hash.get("size")) {
                    font.set_size(f64::try_convert(v)?);
                }
                if let Some(v) = hash.get(ruby.to_symbol("name")).or_else(|| hash.get("name")) {
                    font.set_name(String::try_convert(v)?);
                }
                if let Some(v) = hash.get(ruby.to_symbol("color")).or_else(|| hash.get("color")) {
                    let valid = validate_hex_color(ruby, &String::try_convert(v)?)?;
                    font.color_mut().set_argb_str(valid);
                }
                if let Some(v) = hash
                    .get(ruby.to_symbol("underline"))
                    .or_else(|| hash.get("underline"))
                {
                    let u = parse_underline(ruby, v)?;
                    font.font_underline_mut().set_val(u);
                }
            }
            rich_text.add_rich_text_elements(elem);
        }
        rb_self.with_cell_mut(ruby, |c| {
            c.set_rich_text(rich_text);
            Ok(())
        })
    }

    fn rich_text_runs(ruby: &Ruby, rb_self: &Self) -> Result<Option<RArray>, Error> {
        rb_self.with_existing_cell(ruby, None, |c| match c.raw_value().rich_text() {
            Some(rt) => {
                let arr = ruby.ary_new();
                for elem in rt.rich_text_elements() {
                    let h = ruby.hash_new();
                    h.aset(ruby.to_symbol("text"), elem.text())?;
                    if let Some(font) = elem.run_properties() {
                        h.aset(ruby.to_symbol("name"), font.name())?;
                        h.aset(ruby.to_symbol("size"), font.size())?;
                        h.aset(ruby.to_symbol("bold"), font.bold())?;
                        h.aset(ruby.to_symbol("italic"), font.italic())?;
                        h.aset(ruby.to_symbol("strikethrough"), font.strikethrough())?;
                        h.aset(ruby.to_symbol("underline"), font.underline())?;
                        h.aset(ruby.to_symbol("color"), font.color().argb_str())?;
                    }
                    arr.push(h)?;
                }
                Ok(Some(arr))
            }
            None => Ok(None),
        })
    }

    fn hyperlink(ruby: &Ruby, rb_self: &Self) -> Result<Option<RHash>, Error> {
        rb_self.with_existing_cell(ruby, None, |c| match c.hyperlink() {
            Some(hl) => {
                let h = ruby.hash_new();
                h.aset(ruby.to_symbol("url"), hl.url())?;
                h.aset(ruby.to_symbol("tooltip"), hl.tooltip())?;
                h.aset(ruby.to_symbol("location"), hl.location())?;
                Ok(Some(h))
            }
            None => Ok(None),
        })
    }

    fn set_hyperlink(ruby: &Ruby, rb_self: &Self, args: &[Value]) -> Result<(), Error> {
        let scanned =
            scan_args::<(String,), (Option<String>, Option<bool>), (), (), (), ()>(args)?;
        let (url,) = scanned.required;
        let (tooltip_opt, location_opt) = scanned.optional;
        let tooltip = tooltip_opt.unwrap_or_default();
        let location = location_opt.unwrap_or(false);
        rb_self.with_cell_mut(ruby, |c| {
            let hl = c.hyperlink_mut();
            hl.set_url(url);
            hl.set_tooltip(tooltip);
            hl.set_location(location);
            Ok(())
        })
    }

    fn style(&self) -> RbStyle {
        RbStyle::from_owner(StyleOwner::Cell {
            sheet: self.sheet.clone(),
            coord: self.coord,
        })
    }

    fn set_style(ruby: &Ruby, rb_self: &Self, style: &RbStyle) -> Result<(), Error> {
        let cloned = style.owner.clone_style(ruby)?;
        rb_self.with_cell_mut(ruby, |c| {
            c.set_style(cloned);
            Ok(())
        })
    }

    fn inspect(&self) -> String {
        format!("#<UmyaSpreadsheet::Cell {}>", self.coordinate())
    }
}

pub fn define(ruby: &Ruby, module: &RModule) -> Result<(), Error> {
    let cell_class = module.define_class("Cell", ruby.class_object())?;
    cell_class.define_method("coordinate", method!(RbCell::coordinate, 0))?;
    cell_class.define_method("col", method!(RbCell::col, 0))?;
    cell_class.define_method("row", method!(RbCell::row, 0))?;
    cell_class.define_method("value", method!(RbCell::value, 0))?;
    cell_class.define_method("typed_value", method!(RbCell::typed_value, 0))?;
    cell_class.define_method("value_number", method!(RbCell::value_number, 0))?;
    cell_class.define_method("formatted_value", method!(RbCell::formatted_value, 0))?;
    cell_class.define_method("data_type", method!(RbCell::data_type, 0))?;
    cell_class.define_method("value=", method!(RbCell::set_typed_value, 1))?;
    cell_class.define_method("set_value", method!(RbCell::set_value, 1))?;
    cell_class.define_method("set_value_string", method!(RbCell::set_value_string, 1))?;
    cell_class.define_method("set_value_number", method!(RbCell::set_value_number, 1))?;
    cell_class.define_method("set_value_bool", method!(RbCell::set_value_bool, 1))?;
    cell_class.define_method("set_blank", method!(RbCell::set_blank, 0))?;
    cell_class.define_method("set_error", method!(RbCell::set_error, 1))?;
    cell_class.define_method("is_formula?", method!(RbCell::is_formula, 0))?;
    cell_class.define_method("formula?", method!(RbCell::is_formula, 0))?;
    cell_class.define_method("formula", method!(RbCell::formula, 0))?;
    cell_class.define_method("formula=", method!(RbCell::set_formula, 1))?;
    cell_class.define_method("set_formula", method!(RbCell::set_formula, 1))?;
    cell_class.define_method("remove_formula", method!(RbCell::remove_formula, 0))?;
    cell_class.define_method(
        "set_formula_result_default",
        method!(RbCell::set_formula_result_default, 1),
    )?;
    cell_class.define_method(
        "set_formula_result_number",
        method!(RbCell::set_formula_result_number, 1),
    )?;
    cell_class.define_method(
        "set_formula_result_bool",
        method!(RbCell::set_formula_result_bool, 1),
    )?;
    cell_class.define_method(
        "set_formula_result_string",
        method!(RbCell::set_formula_result_string, 1),
    )?;
    cell_class.define_method(
        "set_formula_result_blank",
        method!(RbCell::set_formula_result_blank, 0),
    )?;
    cell_class.define_method("empty?", method!(RbCell::is_empty, 0))?;
    cell_class.define_method("error?", method!(RbCell::is_error, 0))?;
    cell_class.define_method("set_rich_text", method!(RbCell::set_rich_text, 1))?;
    cell_class.define_method("rich_text_runs", method!(RbCell::rich_text_runs, 0))?;
    cell_class.define_method("hyperlink", method!(RbCell::hyperlink, 0))?;
    cell_class.define_method("set_hyperlink", method!(RbCell::set_hyperlink, -1))?;
    cell_class.define_method("style", method!(RbCell::style, 0))?;
    cell_class.define_method("style=", method!(RbCell::set_style, 1))?;
    cell_class.define_method("set_style", method!(RbCell::set_style, 1))?;
    cell_class.define_method("inspect", method!(RbCell::inspect, 0))?;

    Ok(())
}
