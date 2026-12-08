use std::sync::{Arc, Mutex};

use magnus::{function, method, prelude::*, Error, RModule, Ruby, TryConvert, Value};
use umya_spreadsheet::{
    helper::number_format::to_formatted_string, Color, Fill, PatternFill, Style,
};

use crate::state::{
    border_style_to_str, horizontal_align_to_str, parse_border_style, parse_horizontal_align,
    parse_pattern_type, parse_underline, parse_vertical_align, pattern_type_to_str, umya_err,
    validate_hex_color, vertical_align_to_str, StyleOwner,
};

#[derive(Clone)]
#[magnus::wrap(class = "UmyaSpreadsheet::Style", free_immediately, size)]
pub struct RbStyle {
    pub owner: StyleOwner,
}

impl RbStyle {
    pub fn new() -> Self {
        Self {
            owner: StyleOwner::Owned(Arc::new(Mutex::new(Style::default()))),
        }
    }

    pub fn from_owner(owner: StyleOwner) -> Self {
        Self { owner }
    }

    fn font(&self) -> RbFont {
        RbFont {
            owner: self.owner.clone(),
        }
    }

    fn fill(&self) -> RbFill {
        RbFill {
            owner: self.owner.clone(),
        }
    }

    fn borders(&self) -> RbBorders {
        RbBorders {
            owner: self.owner.clone(),
        }
    }

    fn alignment(&self) -> RbAlignment {
        RbAlignment {
            owner: self.owner.clone(),
        }
    }

    fn numbering_format(&self) -> RbNumberingFormat {
        RbNumberingFormat {
            owner: self.owner.clone(),
        }
    }

    fn detached_copy(ruby: &Ruby, rb_self: &Self) -> Result<Self, Error> {
        let cloned = rb_self.owner.clone_style(ruby)?;
        Ok(Self::from_owner(StyleOwner::Owned(Arc::new(Mutex::new(
            cloned,
        )))))
    }

    fn equal(ruby: &Ruby, rb_self: &Self, other: Value) -> Result<bool, Error> {
        let Ok(other) = <&RbStyle>::try_convert(other) else {
            return Ok(false);
        };
        let other_style = other.owner.clone_style(ruby)?;
        rb_self.owner.with_style(ruby, |s| Ok(*s == other_style))
    }

    fn background_color(ruby: &Ruby, rb_self: &Self) -> Result<Option<String>, Error> {
        rb_self
            .owner
            .with_style(ruby, |s| Ok(s.background_color().map(|c| c.argb_str())))
    }

    fn set_background_color(ruby: &Ruby, rb_self: &Self, hex: String) -> Result<(), Error> {
        let valid = validate_hex_color(ruby, &hex)?;
        rb_self.owner.with_style_mut(ruby, |s| {
            s.set_background_color(valid);
            Ok(())
        })
    }

    fn set_background_color_with_pattern(
        ruby: &Ruby,
        rb_self: &Self,
        color1: String,
        color2: String,
        pattern: Value,
    ) -> Result<(), Error> {
        let c1 = validate_hex_color(ruby, &color1)?;
        let c2 = validate_hex_color(ruby, &color2)?;
        let pat = parse_pattern_type(ruby, pattern)?;
        rb_self.owner.with_style_mut(ruby, |s| {
            s.set_background_color_with_pattern(c1, c2, pat);
            Ok(())
        })
    }

    fn number_format_code(ruby: &Ruby, rb_self: &Self) -> Result<Option<String>, Error> {
        rb_self.owner.with_style(ruby, |s| {
            Ok(s.number_format().map(|nf| nf.format_code().to_string()))
        })
    }

    fn set_number_format_code(ruby: &Ruby, rb_self: &Self, code: String) -> Result<(), Error> {
        rb_self.owner.with_style_mut(ruby, |s| {
            s.number_format_mut().set_format_code(code);
            Ok(())
        })
    }

    fn format_value(
        ruby: &Ruby,
        rb_self: &Self,
        value: String,
    ) -> Result<String, Error> {
        rb_self.owner.with_style(ruby, |s| {
            let code = s
                .number_format()
                .map(|nf| nf.format_code())
                .unwrap_or("General");
            Ok(to_formatted_string(&value, code))
        })
    }

    fn remove_font(ruby: &Ruby, rb_self: &Self) -> Result<(), Error> {
        rb_self.owner.with_style_mut(ruby, |s| {
            s.remove_font();
            Ok(())
        })
    }

    fn remove_fill(ruby: &Ruby, rb_self: &Self) -> Result<(), Error> {
        rb_self.owner.with_style_mut(ruby, |s| {
            s.remove_fill();
            Ok(())
        })
    }

    fn remove_borders(ruby: &Ruby, rb_self: &Self) -> Result<(), Error> {
        rb_self.owner.with_style_mut(ruby, |s| {
            s.remove_borders();
            Ok(())
        })
    }

    fn remove_alignment(ruby: &Ruby, rb_self: &Self) -> Result<(), Error> {
        rb_self.owner.with_style_mut(ruby, |s| {
            s.remove_alignment();
            Ok(())
        })
    }

    fn remove_numbering_format(ruby: &Ruby, rb_self: &Self) -> Result<(), Error> {
        rb_self.owner.with_style_mut(ruby, |s| {
            s.remove_numbering_format();
            Ok(())
        })
    }
}

#[derive(Clone)]
#[magnus::wrap(class = "UmyaSpreadsheet::Font", free_immediately, size)]
pub struct RbFont {
    owner: StyleOwner,
}

impl RbFont {
    fn name(ruby: &Ruby, rb_self: &Self) -> Result<String, Error> {
        rb_self.owner.with_style(ruby, |s| {
            Ok(s.font()
                .map(|f| f.name().to_string())
                .unwrap_or_else(|| "Calibri".to_string()))
        })
    }

    fn set_name(ruby: &Ruby, rb_self: &Self, name: String) -> Result<(), Error> {
        rb_self.owner.with_style_mut(ruby, |s| {
            s.font_mut().set_name(name);
            Ok(())
        })
    }

    fn size(ruby: &Ruby, rb_self: &Self) -> Result<f64, Error> {
        rb_self
            .owner
            .with_style(ruby, |s| Ok(s.font().map(|f| f.size()).unwrap_or(11.0)))
    }

    fn set_size(ruby: &Ruby, rb_self: &Self, size: f64) -> Result<(), Error> {
        if size <= 0.0 || !size.is_finite() {
            return Err(umya_err(ruby, "Font size must be a positive finite number"));
        }
        rb_self.owner.with_style_mut(ruby, |s| {
            s.font_mut().set_size(size);
            Ok(())
        })
    }

    fn bold(ruby: &Ruby, rb_self: &Self) -> Result<bool, Error> {
        rb_self
            .owner
            .with_style(ruby, |s| Ok(s.font().is_some_and(|f| f.bold())))
    }

    fn set_bold(ruby: &Ruby, rb_self: &Self, val: bool) -> Result<(), Error> {
        rb_self.owner.with_style_mut(ruby, |s| {
            s.font_mut().set_bold(val);
            Ok(())
        })
    }

    fn italic(ruby: &Ruby, rb_self: &Self) -> Result<bool, Error> {
        rb_self
            .owner
            .with_style(ruby, |s| Ok(s.font().is_some_and(|f| f.italic())))
    }

    fn set_italic(ruby: &Ruby, rb_self: &Self, val: bool) -> Result<(), Error> {
        rb_self.owner.with_style_mut(ruby, |s| {
            s.font_mut().set_italic(val);
            Ok(())
        })
    }

    fn underline(ruby: &Ruby, rb_self: &Self) -> Result<String, Error> {
        rb_self.owner.with_style(ruby, |s| {
            Ok(s.font()
                .map(|f| f.underline().to_string())
                .unwrap_or_else(|| "none".to_string()))
        })
    }

    fn set_underline(ruby: &Ruby, rb_self: &Self, val: Value) -> Result<(), Error> {
        let u = parse_underline(ruby, val)?;
        rb_self.owner.with_style_mut(ruby, |s| {
            s.font_mut().font_underline_mut().set_val(u);
            Ok(())
        })
    }

    fn strikethrough(ruby: &Ruby, rb_self: &Self) -> Result<bool, Error> {
        rb_self
            .owner
            .with_style(ruby, |s| Ok(s.font().is_some_and(|f| f.strikethrough())))
    }

    fn set_strikethrough(ruby: &Ruby, rb_self: &Self, val: bool) -> Result<(), Error> {
        rb_self.owner.with_style_mut(ruby, |s| {
            s.font_mut().set_strikethrough(val);
            Ok(())
        })
    }

    fn color(ruby: &Ruby, rb_self: &Self) -> Result<Option<String>, Error> {
        rb_self
            .owner
            .with_style(ruby, |s| Ok(s.font().map(|f| f.color().argb_str())))
    }

    fn set_color(ruby: &Ruby, rb_self: &Self, hex: String) -> Result<(), Error> {
        let valid = validate_hex_color(ruby, &hex)?;
        rb_self.owner.with_style_mut(ruby, |s| {
            s.font_mut().color_mut().set_argb_str(valid);
            Ok(())
        })
    }
}

#[derive(Clone)]
#[magnus::wrap(class = "UmyaSpreadsheet::Fill", free_immediately, size)]
pub struct RbFill {
    owner: StyleOwner,
}

impl RbFill {
    fn pattern_type(ruby: &Ruby, rb_self: &Self) -> Result<Option<String>, Error> {
        rb_self.owner.with_style(ruby, |s| {
            Ok(s.fill()
                .and_then(|f| f.pattern_fill())
                .map(|pf| pattern_type_to_str(pf.pattern_type()).to_string()))
        })
    }

    fn set_pattern_type(ruby: &Ruby, rb_self: &Self, val: Value) -> Result<(), Error> {
        let pat = parse_pattern_type(ruby, val)?;
        rb_self.owner.with_style_mut(ruby, |s| {
            s.fill_mut().pattern_fill_mut().set_pattern_type(pat);
            Ok(())
        })
    }

    fn foreground_color(ruby: &Ruby, rb_self: &Self) -> Result<Option<String>, Error> {
        rb_self.owner.with_style(ruby, |s| {
            Ok(s.fill()
                .and_then(|f| f.pattern_fill())
                .and_then(|pf| pf.foreground_color())
                .map(|c| c.argb_str()))
        })
    }

    fn set_foreground_color(ruby: &Ruby, rb_self: &Self, hex: String) -> Result<(), Error> {
        let valid = validate_hex_color(ruby, &hex)?;
        rb_self.owner.with_style_mut(ruby, |s| {
            s.fill_mut()
                .pattern_fill_mut()
                .foreground_color_mut()
                .set_argb_str(valid);
            Ok(())
        })
    }

    fn background_color(ruby: &Ruby, rb_self: &Self) -> Result<Option<String>, Error> {
        rb_self.owner.with_style(ruby, |s| {
            Ok(s.fill()
                .and_then(|f| f.pattern_fill())
                .and_then(|pf| pf.background_color())
                .map(|c| c.argb_str()))
        })
    }

    fn set_background_color(ruby: &Ruby, rb_self: &Self, hex: String) -> Result<(), Error> {
        let valid = validate_hex_color(ruby, &hex)?;
        rb_self.owner.with_style_mut(ruby, |s| {
            s.fill_mut()
                .pattern_fill_mut()
                .background_color_mut()
                .set_argb_str(valid);
            Ok(())
        })
    }

    fn set_solid(ruby: &Ruby, rb_self: &Self, hex: String) -> Result<(), Error> {
        let valid = validate_hex_color(ruby, &hex)?;
        rb_self.owner.with_style_mut(ruby, |s| {
            let mut pf = PatternFill::default();
            pf.set_pattern_type(umya_spreadsheet::PatternValues::Solid);
            let mut color = Color::default();
            color.set_argb_str(valid);
            pf.set_foreground_color(color);
            let mut fill = Fill::default();
            fill.set_pattern_fill(pf);
            s.set_fill(fill);
            Ok(())
        })
    }
}

#[derive(Clone, Copy)]
pub enum BorderSideKind {
    Left,
    Right,
    Top,
    Bottom,
    Diagonal,
    Vertical,
    Horizontal,
}

#[derive(Clone)]
#[magnus::wrap(class = "UmyaSpreadsheet::Borders", free_immediately, size)]
pub struct RbBorders {
    owner: StyleOwner,
}

impl RbBorders {
    fn side(&self, kind: BorderSideKind) -> RbBorder {
        RbBorder {
            owner: self.owner.clone(),
            kind,
        }
    }

    fn left(&self) -> RbBorder {
        self.side(BorderSideKind::Left)
    }

    fn right(&self) -> RbBorder {
        self.side(BorderSideKind::Right)
    }

    fn top(&self) -> RbBorder {
        self.side(BorderSideKind::Top)
    }

    fn bottom(&self) -> RbBorder {
        self.side(BorderSideKind::Bottom)
    }

    fn diagonal(&self) -> RbBorder {
        self.side(BorderSideKind::Diagonal)
    }

    fn vertical(&self) -> RbBorder {
        self.side(BorderSideKind::Vertical)
    }

    fn horizontal(&self) -> RbBorder {
        self.side(BorderSideKind::Horizontal)
    }

    fn diagonal_down(ruby: &Ruby, rb_self: &Self) -> Result<bool, Error> {
        rb_self
            .owner
            .with_style(ruby, |s| Ok(s.borders().is_some_and(|b| b.diagonal_down())))
    }

    fn set_diagonal_down(ruby: &Ruby, rb_self: &Self, val: bool) -> Result<(), Error> {
        rb_self.owner.with_style_mut(ruby, |s| {
            s.borders_mut().set_diagonal_down(val);
            Ok(())
        })
    }

    fn diagonal_up(ruby: &Ruby, rb_self: &Self) -> Result<bool, Error> {
        rb_self
            .owner
            .with_style(ruby, |s| Ok(s.borders().is_some_and(|b| b.diagonal_up())))
    }

    fn set_diagonal_up(ruby: &Ruby, rb_self: &Self, val: bool) -> Result<(), Error> {
        rb_self.owner.with_style_mut(ruby, |s| {
            s.borders_mut().set_diagonal_up(val);
            Ok(())
        })
    }

    fn set_all(ruby: &Ruby, rb_self: &Self, style_val: Value) -> Result<(), Error> {
        let bs = parse_border_style(ruby, style_val)?;
        rb_self.owner.with_style_mut(ruby, |s| {
            let b = s.borders_mut();
            b.left_mut().set_style(bs.clone());
            b.right_mut().set_style(bs.clone());
            b.top_mut().set_style(bs.clone());
            b.bottom_mut().set_style(bs);
            Ok(())
        })
    }
}

#[derive(Clone)]
#[magnus::wrap(class = "UmyaSpreadsheet::Border", free_immediately, size)]
pub struct RbBorder {
    owner: StyleOwner,
    kind: BorderSideKind,
}

impl RbBorder {
    fn get_side<'a>(&self, s: &'a Style) -> Option<&'a umya_spreadsheet::Border> {
        let b = s.borders()?;
        Some(match self.kind {
            BorderSideKind::Left => b.left(),
            BorderSideKind::Right => b.right(),
            BorderSideKind::Top => b.top(),
            BorderSideKind::Bottom => b.bottom(),
            BorderSideKind::Diagonal => b.diagonal(),
            BorderSideKind::Vertical => b.vertical(),
            BorderSideKind::Horizontal => b.horizontal(),
        })
    }

    fn get_side_mut<'a>(&self, s: &'a mut Style) -> &'a mut umya_spreadsheet::Border {
        let b = s.borders_mut();
        match self.kind {
            BorderSideKind::Left => b.left_mut(),
            BorderSideKind::Right => b.right_mut(),
            BorderSideKind::Top => b.top_mut(),
            BorderSideKind::Bottom => b.bottom_mut(),
            BorderSideKind::Diagonal => b.diagonal_mut(),
            BorderSideKind::Vertical => b.vertical_mut(),
            BorderSideKind::Horizontal => b.horizontal_mut(),
        }
    }

    fn border_style(ruby: &Ruby, rb_self: &Self) -> Result<String, Error> {
        rb_self.owner.with_style(ruby, |s| {
            Ok(rb_self
                .get_side(s)
                .map(|side| border_style_to_str(side.style()).to_string())
                .unwrap_or_else(|| "none".to_string()))
        })
    }

    fn set_border_style(ruby: &Ruby, rb_self: &Self, val: Value) -> Result<(), Error> {
        let bs = parse_border_style(ruby, val)?;
        rb_self.owner.with_style_mut(ruby, |s| {
            rb_self.get_side_mut(s).set_style(bs);
            Ok(())
        })
    }

    fn color(ruby: &Ruby, rb_self: &Self) -> Result<Option<String>, Error> {
        rb_self.owner.with_style(ruby, |s| {
            Ok(rb_self
                .get_side(s)
                .and_then(|side| side.color())
                .map(|c| c.argb_str()))
        })
    }

    fn set_color(ruby: &Ruby, rb_self: &Self, hex: String) -> Result<(), Error> {
        let valid = validate_hex_color(ruby, &hex)?;
        rb_self.owner.with_style_mut(ruby, |s| {
            let mut color = Color::default();
            color.set_argb_str(valid);
            rb_self.get_side_mut(s).set_color(color);
            Ok(())
        })
    }
}

#[derive(Clone)]
#[magnus::wrap(class = "UmyaSpreadsheet::Alignment", free_immediately, size)]
pub struct RbAlignment {
    owner: StyleOwner,
}

impl RbAlignment {
    fn horizontal(ruby: &Ruby, rb_self: &Self) -> Result<Option<String>, Error> {
        rb_self.owner.with_style(ruby, |s| {
            Ok(s.alignment()
                .map(|a| horizontal_align_to_str(a.horizontal()).to_string()))
        })
    }

    fn set_horizontal(ruby: &Ruby, rb_self: &Self, val: Value) -> Result<(), Error> {
        let h = parse_horizontal_align(ruby, val)?;
        rb_self.owner.with_style_mut(ruby, |s| {
            s.alignment_mut().set_horizontal(h);
            Ok(())
        })
    }

    fn vertical(ruby: &Ruby, rb_self: &Self) -> Result<Option<String>, Error> {
        rb_self.owner.with_style(ruby, |s| {
            Ok(s.alignment()
                .map(|a| vertical_align_to_str(a.vertical()).to_string()))
        })
    }

    fn set_vertical(ruby: &Ruby, rb_self: &Self, val: Value) -> Result<(), Error> {
        let v = parse_vertical_align(ruby, val)?;
        rb_self.owner.with_style_mut(ruby, |s| {
            s.alignment_mut().set_vertical(v);
            Ok(())
        })
    }

    fn wrap_text(ruby: &Ruby, rb_self: &Self) -> Result<bool, Error> {
        rb_self
            .owner
            .with_style(ruby, |s| Ok(s.alignment().is_some_and(|a| a.wrap_text())))
    }

    fn set_wrap_text(ruby: &Ruby, rb_self: &Self, val: bool) -> Result<(), Error> {
        rb_self.owner.with_style_mut(ruby, |s| {
            s.alignment_mut().set_wrap_text(val);
            Ok(())
        })
    }

    fn text_rotation(ruby: &Ruby, rb_self: &Self) -> Result<u32, Error> {
        rb_self.owner.with_style(ruby, |s| {
            Ok(s.alignment().map(|a| a.text_rotation()).unwrap_or(0))
        })
    }

    fn set_text_rotation(ruby: &Ruby, rb_self: &Self, val: u32) -> Result<(), Error> {
        rb_self.owner.with_style_mut(ruby, |s| {
            s.alignment_mut().set_text_rotation(val);
            Ok(())
        })
    }

    fn indent(ruby: &Ruby, rb_self: &Self) -> Result<u32, Error> {
        rb_self
            .owner
            .with_style(ruby, |s| Ok(s.alignment().map(|a| a.indent()).unwrap_or(0)))
    }

    fn set_indent(ruby: &Ruby, rb_self: &Self, val: u32) -> Result<(), Error> {
        rb_self.owner.with_style_mut(ruby, |s| {
            s.alignment_mut().set_indent(val);
            Ok(())
        })
    }
}

#[derive(Clone)]
#[magnus::wrap(class = "UmyaSpreadsheet::NumberingFormat", free_immediately, size)]
pub struct RbNumberingFormat {
    owner: StyleOwner,
}

impl RbNumberingFormat {
    fn format_code(ruby: &Ruby, rb_self: &Self) -> Result<String, Error> {
        rb_self.owner.with_style(ruby, |s| {
            Ok(s.numbering_format()
                .map(|nf| nf.format_code().to_string())
                .unwrap_or_else(|| "General".to_string()))
        })
    }

    fn set_format_code(ruby: &Ruby, rb_self: &Self, code: String) -> Result<(), Error> {
        rb_self.owner.with_style_mut(ruby, |s| {
            s.numbering_format_mut().set_format_code(code);
            Ok(())
        })
    }

    fn number_format_id(ruby: &Ruby, rb_self: &Self) -> Result<u32, Error> {
        rb_self.owner.with_style(ruby, |s| {
            Ok(s.numbering_format()
                .map(|nf| nf.number_format_id())
                .unwrap_or(0))
        })
    }

    fn set_number_format_id(ruby: &Ruby, rb_self: &Self, id: u32) -> Result<(), Error> {
        rb_self.owner.with_style_mut(ruby, |s| {
            s.numbering_format_mut().set_number_format_id(id);
            Ok(())
        })
    }
}

pub fn define(ruby: &Ruby, module: &RModule) -> Result<(), Error> {
    let style_class = module.define_class("Style", ruby.class_object())?;
    style_class.define_singleton_method("new", function!(RbStyle::new, 0))?;
    style_class.define_method("dup", method!(RbStyle::detached_copy, 0))?;
    style_class.define_method("clone", method!(RbStyle::detached_copy, 0))?;
    style_class.define_method("==", method!(RbStyle::equal, 1))?;
    style_class.define_method("font", method!(RbStyle::font, 0))?;
    style_class.define_method("fill", method!(RbStyle::fill, 0))?;
    style_class.define_method("borders", method!(RbStyle::borders, 0))?;
    style_class.define_method("alignment", method!(RbStyle::alignment, 0))?;
    style_class.define_method("numbering_format", method!(RbStyle::numbering_format, 0))?;
    style_class.define_method("number_format", method!(RbStyle::numbering_format, 0))?;
    style_class.define_method("background_color", method!(RbStyle::background_color, 0))?;
    style_class.define_method(
        "set_background_color",
        method!(RbStyle::set_background_color, 1),
    )?;
    style_class.define_method("background_color=", method!(RbStyle::set_background_color, 1))?;
    style_class.define_method(
        "set_background_color_with_pattern",
        method!(RbStyle::set_background_color_with_pattern, 3),
    )?;
    style_class.define_method(
        "number_format_code",
        method!(RbStyle::number_format_code, 0),
    )?;
    style_class.define_method(
        "number_format_code=",
        method!(RbStyle::set_number_format_code, 1),
    )?;
    style_class.define_method("format_value", method!(RbStyle::format_value, 1))?;
    style_class.define_method("remove_font", method!(RbStyle::remove_font, 0))?;
    style_class.define_method("remove_fill", method!(RbStyle::remove_fill, 0))?;
    style_class.define_method("remove_borders", method!(RbStyle::remove_borders, 0))?;
    style_class.define_method("remove_alignment", method!(RbStyle::remove_alignment, 0))?;
    style_class.define_method(
        "remove_numbering_format",
        method!(RbStyle::remove_numbering_format, 0),
    )?;

    let font_class = module.define_class("Font", ruby.class_object())?;
    font_class.define_method("name", method!(RbFont::name, 0))?;
    font_class.define_method("name=", method!(RbFont::set_name, 1))?;
    font_class.define_method("set_name", method!(RbFont::set_name, 1))?;
    font_class.define_method("size", method!(RbFont::size, 0))?;
    font_class.define_method("size=", method!(RbFont::set_size, 1))?;
    font_class.define_method("set_size", method!(RbFont::set_size, 1))?;
    font_class.define_method("bold", method!(RbFont::bold, 0))?;
    font_class.define_method("bold?", method!(RbFont::bold, 0))?;
    font_class.define_method("bold=", method!(RbFont::set_bold, 1))?;
    font_class.define_method("set_bold", method!(RbFont::set_bold, 1))?;
    font_class.define_method("italic", method!(RbFont::italic, 0))?;
    font_class.define_method("italic?", method!(RbFont::italic, 0))?;
    font_class.define_method("italic=", method!(RbFont::set_italic, 1))?;
    font_class.define_method("set_italic", method!(RbFont::set_italic, 1))?;
    font_class.define_method("underline", method!(RbFont::underline, 0))?;
    font_class.define_method("underline=", method!(RbFont::set_underline, 1))?;
    font_class.define_method("set_underline", method!(RbFont::set_underline, 1))?;
    font_class.define_method("strikethrough", method!(RbFont::strikethrough, 0))?;
    font_class.define_method("strikethrough?", method!(RbFont::strikethrough, 0))?;
    font_class.define_method("strikethrough=", method!(RbFont::set_strikethrough, 1))?;
    font_class.define_method("set_strikethrough", method!(RbFont::set_strikethrough, 1))?;
    font_class.define_method("color", method!(RbFont::color, 0))?;
    font_class.define_method("color=", method!(RbFont::set_color, 1))?;
    font_class.define_method("set_color", method!(RbFont::set_color, 1))?;

    let fill_class = module.define_class("Fill", ruby.class_object())?;
    fill_class.define_method("pattern_type", method!(RbFill::pattern_type, 0))?;
    fill_class.define_method("pattern_type=", method!(RbFill::set_pattern_type, 1))?;
    fill_class.define_method("set_pattern_type", method!(RbFill::set_pattern_type, 1))?;
    fill_class.define_method("foreground_color", method!(RbFill::foreground_color, 0))?;
    fill_class.define_method(
        "foreground_color=",
        method!(RbFill::set_foreground_color, 1),
    )?;
    fill_class.define_method(
        "set_foreground_color",
        method!(RbFill::set_foreground_color, 1),
    )?;
    fill_class.define_method("background_color", method!(RbFill::background_color, 0))?;
    fill_class.define_method(
        "background_color=",
        method!(RbFill::set_background_color, 1),
    )?;
    fill_class.define_method(
        "set_background_color",
        method!(RbFill::set_background_color, 1),
    )?;
    fill_class.define_method("set_solid", method!(RbFill::set_solid, 1))?;

    let borders_class = module.define_class("Borders", ruby.class_object())?;
    borders_class.define_method("left", method!(RbBorders::left, 0))?;
    borders_class.define_method("right", method!(RbBorders::right, 0))?;
    borders_class.define_method("top", method!(RbBorders::top, 0))?;
    borders_class.define_method("bottom", method!(RbBorders::bottom, 0))?;
    borders_class.define_method("diagonal", method!(RbBorders::diagonal, 0))?;
    borders_class.define_method("vertical", method!(RbBorders::vertical, 0))?;
    borders_class.define_method("horizontal", method!(RbBorders::horizontal, 0))?;
    borders_class.define_method("diagonal_down", method!(RbBorders::diagonal_down, 0))?;
    borders_class.define_method("diagonal_down?", method!(RbBorders::diagonal_down, 0))?;
    borders_class.define_method("diagonal_down=", method!(RbBorders::set_diagonal_down, 1))?;
    borders_class.define_method("diagonal_up", method!(RbBorders::diagonal_up, 0))?;
    borders_class.define_method("diagonal_up?", method!(RbBorders::diagonal_up, 0))?;
    borders_class.define_method("diagonal_up=", method!(RbBorders::set_diagonal_up, 1))?;
    borders_class.define_method("set_all", method!(RbBorders::set_all, 1))?;

    let border_class = module.define_class("Border", ruby.class_object())?;
    border_class.define_method("border_style", method!(RbBorder::border_style, 0))?;
    border_class.define_method("style", method!(RbBorder::border_style, 0))?;
    border_class.define_method("border_style=", method!(RbBorder::set_border_style, 1))?;
    border_class.define_method("style=", method!(RbBorder::set_border_style, 1))?;
    border_class.define_method("set_border_style", method!(RbBorder::set_border_style, 1))?;
    border_class.define_method("color", method!(RbBorder::color, 0))?;
    border_class.define_method("color=", method!(RbBorder::set_color, 1))?;
    border_class.define_method("set_color", method!(RbBorder::set_color, 1))?;

    let align_class = module.define_class("Alignment", ruby.class_object())?;
    align_class.define_method("horizontal", method!(RbAlignment::horizontal, 0))?;
    align_class.define_method("horizontal=", method!(RbAlignment::set_horizontal, 1))?;
    align_class.define_method("set_horizontal", method!(RbAlignment::set_horizontal, 1))?;
    align_class.define_method("vertical", method!(RbAlignment::vertical, 0))?;
    align_class.define_method("vertical=", method!(RbAlignment::set_vertical, 1))?;
    align_class.define_method("set_vertical", method!(RbAlignment::set_vertical, 1))?;
    align_class.define_method("wrap_text", method!(RbAlignment::wrap_text, 0))?;
    align_class.define_method("wrap_text?", method!(RbAlignment::wrap_text, 0))?;
    align_class.define_method("wrap_text=", method!(RbAlignment::set_wrap_text, 1))?;
    align_class.define_method("set_wrap_text", method!(RbAlignment::set_wrap_text, 1))?;
    align_class.define_method("text_rotation", method!(RbAlignment::text_rotation, 0))?;
    align_class.define_method("text_rotation=", method!(RbAlignment::set_text_rotation, 1))?;
    align_class.define_method("indent", method!(RbAlignment::indent, 0))?;
    align_class.define_method("indent=", method!(RbAlignment::set_indent, 1))?;

    let nf_class = module.define_class("NumberingFormat", ruby.class_object())?;
    nf_class.define_method("format_code", method!(RbNumberingFormat::format_code, 0))?;
    nf_class.define_method(
        "format_code=",
        method!(RbNumberingFormat::set_format_code, 1),
    )?;
    nf_class.define_method(
        "set_format_code",
        method!(RbNumberingFormat::set_format_code, 1),
    )?;
    nf_class.define_method(
        "number_format_id",
        method!(RbNumberingFormat::number_format_id, 0),
    )?;
    nf_class.define_method(
        "number_format_id=",
        method!(RbNumberingFormat::set_number_format_id, 1),
    )?;

    Ok(())
}
