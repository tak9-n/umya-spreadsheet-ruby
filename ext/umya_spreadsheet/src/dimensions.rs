use magnus::{method, prelude::*, Error, RModule, Ruby, Value};

use crate::state::{
    lock_wb, orientation_to_str, parse_orientation, SheetRef, StyleOwner, WorkbookHandle,
};
use crate::style::RbStyle;

#[derive(Clone)]
#[magnus::wrap(class = "UmyaSpreadsheet::Row", free_immediately, size)]
pub struct RbRow {
    pub sheet: SheetRef,
    pub row_num: u32,
}

impl RbRow {
    pub fn new(sheet: SheetRef, row_num: u32) -> Self {
        Self { sheet, row_num }
    }

    fn row_num(&self) -> u32 {
        self.row_num
    }

    fn height(ruby: &Ruby, rb_self: &Self) -> Result<f64, Error> {
        rb_self.sheet.with_sheet(ruby, |ws| {
            Ok(ws
                .row_dimension(rb_self.row_num)
                .map(|r| r.height())
                .unwrap_or(0.0))
        })
    }

    fn set_height(ruby: &Ruby, rb_self: &Self, val: f64) -> Result<(), Error> {
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.row_dimension_mut(rb_self.row_num).set_height(val);
            Ok(())
        })
    }

    fn descent(ruby: &Ruby, rb_self: &Self) -> Result<f64, Error> {
        rb_self.sheet.with_sheet(ruby, |ws| {
            Ok(ws
                .row_dimension(rb_self.row_num)
                .map(|r| r.descent())
                .unwrap_or(0.0))
        })
    }

    fn set_descent(ruby: &Ruby, rb_self: &Self, val: f64) -> Result<(), Error> {
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.row_dimension_mut(rb_self.row_num).set_descent(val);
            Ok(())
        })
    }

    fn custom_height(ruby: &Ruby, rb_self: &Self) -> Result<bool, Error> {
        rb_self.sheet.with_sheet(ruby, |ws| {
            Ok(ws
                .row_dimension(rb_self.row_num)
                .is_some_and(|r| r.custom_height()))
        })
    }

    fn set_custom_height(ruby: &Ruby, rb_self: &Self, val: bool) -> Result<(), Error> {
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.row_dimension_mut(rb_self.row_num).set_custom_height(val);
            Ok(())
        })
    }

    fn hidden(ruby: &Ruby, rb_self: &Self) -> Result<bool, Error> {
        rb_self.sheet.with_sheet(ruby, |ws| {
            Ok(ws
                .row_dimension(rb_self.row_num)
                .is_some_and(|r| r.hidden()))
        })
    }

    fn set_hidden(ruby: &Ruby, rb_self: &Self, val: bool) -> Result<(), Error> {
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.row_dimension_mut(rb_self.row_num).set_hidden(val);
            Ok(())
        })
    }

    fn thick_top(ruby: &Ruby, rb_self: &Self) -> Result<bool, Error> {
        rb_self.sheet.with_sheet(ruby, |ws| {
            Ok(ws
                .row_dimension(rb_self.row_num)
                .is_some_and(|r| r.thick_top()))
        })
    }

    fn set_thick_top(ruby: &Ruby, rb_self: &Self, val: bool) -> Result<(), Error> {
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.row_dimension_mut(rb_self.row_num).set_thick_top(val);
            Ok(())
        })
    }

    fn thick_bot(ruby: &Ruby, rb_self: &Self) -> Result<bool, Error> {
        rb_self.sheet.with_sheet(ruby, |ws| {
            Ok(ws
                .row_dimension(rb_self.row_num)
                .is_some_and(|r| r.thick_bot()))
        })
    }

    fn set_thick_bot(ruby: &Ruby, rb_self: &Self, val: bool) -> Result<(), Error> {
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.row_dimension_mut(rb_self.row_num).set_thick_bot(val);
            Ok(())
        })
    }

    fn style(&self) -> RbStyle {
        RbStyle::from_owner(StyleOwner::Row {
            sheet: self.sheet.clone(),
            row: self.row_num,
        })
    }

    fn set_style(ruby: &Ruby, rb_self: &Self, style: &RbStyle) -> Result<(), Error> {
        let cloned = style.owner.clone_style(ruby)?;
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.row_dimension_mut(rb_self.row_num).set_style(cloned);
            Ok(())
        })
    }
}

#[derive(Clone)]
#[magnus::wrap(class = "UmyaSpreadsheet::Column", free_immediately, size)]
pub struct RbColumn {
    pub sheet: SheetRef,
    pub col_num: u32,
}

impl RbColumn {
    pub fn new(sheet: SheetRef, col_num: u32) -> Self {
        Self { sheet, col_num }
    }

    fn col_num(&self) -> u32 {
        self.col_num
    }

    fn width(ruby: &Ruby, rb_self: &Self) -> Result<f64, Error> {
        rb_self.sheet.with_sheet(ruby, |ws| {
            Ok(ws
                .column_dimension_by_number(rb_self.col_num)
                .map(|c| c.width())
                .unwrap_or(0.0))
        })
    }

    fn set_width(ruby: &Ruby, rb_self: &Self, val: f64) -> Result<(), Error> {
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.column_dimension_by_number_mut(rb_self.col_num)
                .set_width(val);
            Ok(())
        })
    }

    fn hidden(ruby: &Ruby, rb_self: &Self) -> Result<bool, Error> {
        rb_self.sheet.with_sheet(ruby, |ws| {
            Ok(ws
                .column_dimension_by_number(rb_self.col_num)
                .is_some_and(|c| c.hidden()))
        })
    }

    fn set_hidden(ruby: &Ruby, rb_self: &Self, val: bool) -> Result<(), Error> {
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.column_dimension_by_number_mut(rb_self.col_num)
                .set_hidden(val);
            Ok(())
        })
    }

    fn best_fit(ruby: &Ruby, rb_self: &Self) -> Result<bool, Error> {
        rb_self.sheet.with_sheet(ruby, |ws| {
            Ok(ws
                .column_dimension_by_number(rb_self.col_num)
                .is_some_and(|c| c.best_fit()))
        })
    }

    fn set_best_fit(ruby: &Ruby, rb_self: &Self, val: bool) -> Result<(), Error> {
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.column_dimension_by_number_mut(rb_self.col_num)
                .set_best_fit(val);
            Ok(())
        })
    }

    fn auto_width(ruby: &Ruby, rb_self: &Self) -> Result<bool, Error> {
        rb_self.sheet.with_sheet(ruby, |ws| {
            Ok(ws
                .column_dimension_by_number(rb_self.col_num)
                .is_some_and(|c| c.auto_width()))
        })
    }

    fn set_auto_width(ruby: &Ruby, rb_self: &Self, val: bool) -> Result<(), Error> {
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.column_dimension_by_number_mut(rb_self.col_num)
                .set_auto_width(val);
            Ok(())
        })
    }

    fn style(&self) -> RbStyle {
        RbStyle::from_owner(StyleOwner::Column {
            sheet: self.sheet.clone(),
            col: self.col_num,
        })
    }

    fn set_style(ruby: &Ruby, rb_self: &Self, style: &RbStyle) -> Result<(), Error> {
        let cloned = style.owner.clone_style(ruby)?;
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.column_dimension_by_number_mut(rb_self.col_num)
                .set_style(cloned);
            Ok(())
        })
    }
}

#[derive(Clone)]
#[magnus::wrap(class = "UmyaSpreadsheet::Properties", free_immediately, size)]
pub struct RbProperties {
    pub wb: WorkbookHandle,
}

macro_rules! prop_accessor {
    ($getter:ident, $setter:ident) => {
        fn $getter(ruby: &Ruby, rb_self: &Self) -> Result<String, Error> {
            let guard = lock_wb(ruby, &rb_self.wb)?;
            Ok(guard.wb.properties().$getter().to_string())
        }

        fn $setter(ruby: &Ruby, rb_self: &Self, val: String) -> Result<(), Error> {
            let mut guard = lock_wb(ruby, &rb_self.wb)?;
            guard.wb.properties_mut().$setter(val);
            Ok(())
        }
    };
}

impl RbProperties {
    prop_accessor!(creator, set_creator);
    prop_accessor!(last_modified_by, set_last_modified_by);
    prop_accessor!(created, set_created);
    prop_accessor!(modified, set_modified);
    prop_accessor!(title, set_title);
    prop_accessor!(description, set_description);
    prop_accessor!(subject, set_subject);
    prop_accessor!(keywords, set_keywords);
    prop_accessor!(revision, set_revision);
    prop_accessor!(category, set_category);
    prop_accessor!(version, set_version);
    prop_accessor!(manager, set_manager);
    prop_accessor!(company, set_company);
}

#[derive(Clone)]
#[magnus::wrap(class = "UmyaSpreadsheet::PageSetup", free_immediately, size)]
pub struct RbPageSetup {
    pub sheet: SheetRef,
}

impl RbPageSetup {
    fn paper_size(ruby: &Ruby, rb_self: &Self) -> Result<u32, Error> {
        rb_self
            .sheet
            .with_sheet(ruby, |ws| Ok(ws.page_setup().paper_size()))
    }

    fn set_paper_size(ruby: &Ruby, rb_self: &Self, val: u32) -> Result<(), Error> {
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.page_setup_mut().set_paper_size(val);
            Ok(())
        })
    }

    fn orientation(ruby: &Ruby, rb_self: &Self) -> Result<String, Error> {
        rb_self.sheet.with_sheet(ruby, |ws| {
            Ok(orientation_to_str(ws.page_setup().orientation()).to_string())
        })
    }

    fn set_orientation(ruby: &Ruby, rb_self: &Self, val: Value) -> Result<(), Error> {
        let ori = parse_orientation(ruby, val)?;
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.page_setup_mut().set_orientation(ori);
            Ok(())
        })
    }

    fn scale(ruby: &Ruby, rb_self: &Self) -> Result<u32, Error> {
        rb_self
            .sheet
            .with_sheet(ruby, |ws| Ok(ws.page_setup().scale()))
    }

    fn set_scale(ruby: &Ruby, rb_self: &Self, val: u32) -> Result<(), Error> {
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.page_setup_mut().set_scale(val);
            Ok(())
        })
    }

    fn fit_to_page(ruby: &Ruby, rb_self: &Self) -> Result<bool, Error> {
        rb_self
            .sheet
            .with_sheet(ruby, |ws| Ok(ws.page_setup().fit_to_page()))
    }

    fn set_fit_to_page(ruby: &Ruby, rb_self: &Self, val: bool) -> Result<(), Error> {
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.page_setup_mut().set_fit_to_page(val);
            Ok(())
        })
    }

    fn fit_to_width(ruby: &Ruby, rb_self: &Self) -> Result<u32, Error> {
        rb_self
            .sheet
            .with_sheet(ruby, |ws| Ok(ws.page_setup().fit_to_width()))
    }

    fn set_fit_to_width(ruby: &Ruby, rb_self: &Self, val: u32) -> Result<(), Error> {
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.page_setup_mut().set_fit_to_width(val);
            Ok(())
        })
    }

    fn fit_to_height(ruby: &Ruby, rb_self: &Self) -> Result<u32, Error> {
        rb_self
            .sheet
            .with_sheet(ruby, |ws| Ok(ws.page_setup().fit_to_height()))
    }

    fn set_fit_to_height(ruby: &Ruby, rb_self: &Self, val: u32) -> Result<(), Error> {
        rb_self.sheet.with_sheet_mut(ruby, |ws| {
            ws.page_setup_mut().set_fit_to_height(val);
            Ok(())
        })
    }
}

#[derive(Clone)]
#[magnus::wrap(class = "UmyaSpreadsheet::PageMargins", free_immediately, size)]
pub struct RbPageMargins {
    pub sheet: SheetRef,
}

macro_rules! margin_accessor {
    ($getter:ident, $setter:ident) => {
        fn $getter(ruby: &Ruby, rb_self: &Self) -> Result<f64, Error> {
            rb_self
                .sheet
                .with_sheet(ruby, |ws| Ok(ws.page_margins().$getter()))
        }

        fn $setter(ruby: &Ruby, rb_self: &Self, val: f64) -> Result<(), Error> {
            rb_self.sheet.with_sheet_mut(ruby, |ws| {
                ws.page_margins_mut().$setter(val);
                Ok(())
            })
        }
    };
}

impl RbPageMargins {
    margin_accessor!(left, set_left);
    margin_accessor!(right, set_right);
    margin_accessor!(top, set_top);
    margin_accessor!(bottom, set_bottom);
    margin_accessor!(header, set_header);
    margin_accessor!(footer, set_footer);
}

pub fn define(ruby: &Ruby, module: &RModule) -> Result<(), Error> {
    let row_class = module.define_class("Row", ruby.class_object())?;
    row_class.define_method("row_num", method!(RbRow::row_num, 0))?;
    row_class.define_method("height", method!(RbRow::height, 0))?;
    row_class.define_method("height=", method!(RbRow::set_height, 1))?;
    row_class.define_method("set_height", method!(RbRow::set_height, 1))?;
    row_class.define_method("descent", method!(RbRow::descent, 0))?;
    row_class.define_method("descent=", method!(RbRow::set_descent, 1))?;
    row_class.define_method("custom_height", method!(RbRow::custom_height, 0))?;
    row_class.define_method("custom_height?", method!(RbRow::custom_height, 0))?;
    row_class.define_method("custom_height=", method!(RbRow::set_custom_height, 1))?;
    row_class.define_method("hidden", method!(RbRow::hidden, 0))?;
    row_class.define_method("hidden?", method!(RbRow::hidden, 0))?;
    row_class.define_method("hidden=", method!(RbRow::set_hidden, 1))?;
    row_class.define_method("thick_top", method!(RbRow::thick_top, 0))?;
    row_class.define_method("thick_top=", method!(RbRow::set_thick_top, 1))?;
    row_class.define_method("thick_bot", method!(RbRow::thick_bot, 0))?;
    row_class.define_method("thick_bot=", method!(RbRow::set_thick_bot, 1))?;
    row_class.define_method("style", method!(RbRow::style, 0))?;
    row_class.define_method("style=", method!(RbRow::set_style, 1))?;

    let col_class = module.define_class("Column", ruby.class_object())?;
    col_class.define_method("col_num", method!(RbColumn::col_num, 0))?;
    col_class.define_method("width", method!(RbColumn::width, 0))?;
    col_class.define_method("width=", method!(RbColumn::set_width, 1))?;
    col_class.define_method("set_width", method!(RbColumn::set_width, 1))?;
    col_class.define_method("hidden", method!(RbColumn::hidden, 0))?;
    col_class.define_method("hidden?", method!(RbColumn::hidden, 0))?;
    col_class.define_method("hidden=", method!(RbColumn::set_hidden, 1))?;
    col_class.define_method("best_fit", method!(RbColumn::best_fit, 0))?;
    col_class.define_method("best_fit?", method!(RbColumn::best_fit, 0))?;
    col_class.define_method("best_fit=", method!(RbColumn::set_best_fit, 1))?;
    col_class.define_method("auto_width", method!(RbColumn::auto_width, 0))?;
    col_class.define_method("auto_width?", method!(RbColumn::auto_width, 0))?;
    col_class.define_method("auto_width=", method!(RbColumn::set_auto_width, 1))?;
    col_class.define_method("style", method!(RbColumn::style, 0))?;
    col_class.define_method("style=", method!(RbColumn::set_style, 1))?;

    let prop_class = module.define_class("Properties", ruby.class_object())?;
    macro_rules! reg_prop {
        ($getter:ident, $setter:ident, $name:literal, $setter_name:literal) => {
            prop_class.define_method($name, method!(RbProperties::$getter, 0))?;
            prop_class.define_method($setter_name, method!(RbProperties::$setter, 1))?;
        };
    }
    reg_prop!(creator, set_creator, "creator", "creator=");
    reg_prop!(
        last_modified_by,
        set_last_modified_by,
        "last_modified_by",
        "last_modified_by="
    );
    reg_prop!(created, set_created, "created", "created=");
    reg_prop!(modified, set_modified, "modified", "modified=");
    reg_prop!(title, set_title, "title", "title=");
    reg_prop!(description, set_description, "description", "description=");
    reg_prop!(subject, set_subject, "subject", "subject=");
    reg_prop!(keywords, set_keywords, "keywords", "keywords=");
    reg_prop!(revision, set_revision, "revision", "revision=");
    reg_prop!(category, set_category, "category", "category=");
    reg_prop!(version, set_version, "version", "version=");
    reg_prop!(manager, set_manager, "manager", "manager=");
    reg_prop!(company, set_company, "company", "company=");

    let ps_class = module.define_class("PageSetup", ruby.class_object())?;
    ps_class.define_method("paper_size", method!(RbPageSetup::paper_size, 0))?;
    ps_class.define_method("paper_size=", method!(RbPageSetup::set_paper_size, 1))?;
    ps_class.define_method("orientation", method!(RbPageSetup::orientation, 0))?;
    ps_class.define_method("orientation=", method!(RbPageSetup::set_orientation, 1))?;
    ps_class.define_method("scale", method!(RbPageSetup::scale, 0))?;
    ps_class.define_method("scale=", method!(RbPageSetup::set_scale, 1))?;
    ps_class.define_method("fit_to_page", method!(RbPageSetup::fit_to_page, 0))?;
    ps_class.define_method("fit_to_page?", method!(RbPageSetup::fit_to_page, 0))?;
    ps_class.define_method("fit_to_page=", method!(RbPageSetup::set_fit_to_page, 1))?;
    ps_class.define_method("fit_to_width", method!(RbPageSetup::fit_to_width, 0))?;
    ps_class.define_method("fit_to_width=", method!(RbPageSetup::set_fit_to_width, 1))?;
    ps_class.define_method("fit_to_height", method!(RbPageSetup::fit_to_height, 0))?;
    ps_class.define_method("fit_to_height=", method!(RbPageSetup::set_fit_to_height, 1))?;

    let pm_class = module.define_class("PageMargins", ruby.class_object())?;
    pm_class.define_method("left", method!(RbPageMargins::left, 0))?;
    pm_class.define_method("left=", method!(RbPageMargins::set_left, 1))?;
    pm_class.define_method("right", method!(RbPageMargins::right, 0))?;
    pm_class.define_method("right=", method!(RbPageMargins::set_right, 1))?;
    pm_class.define_method("top", method!(RbPageMargins::top, 0))?;
    pm_class.define_method("top=", method!(RbPageMargins::set_top, 1))?;
    pm_class.define_method("bottom", method!(RbPageMargins::bottom, 0))?;
    pm_class.define_method("bottom=", method!(RbPageMargins::set_bottom, 1))?;
    pm_class.define_method("header", method!(RbPageMargins::header, 0))?;
    pm_class.define_method("header=", method!(RbPageMargins::set_header, 1))?;
    pm_class.define_method("footer", method!(RbPageMargins::footer, 0))?;
    pm_class.define_method("footer=", method!(RbPageMargins::set_footer, 1))?;

    Ok(())
}
