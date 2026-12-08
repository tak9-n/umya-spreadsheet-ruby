# frozen_string_literal: true

require_relative "test_helper"

class UmyaSpreadsheetTest < Minitest::Test
  # Minimal valid 1x1 red PNG
  TINY_PNG_BASE64 = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8DwHwAFBQIAX8jx0gAAAABJRU5ErkJggg=="

  def test_version_and_coordinate_helpers
    assert_equal "0.1.0", UmyaSpreadsheet::VERSION
    assert_equal "3.1.1", UmyaSpreadsheet::UMYA_SPREADSHEET_CRATE_VERSION

    assert_equal 1, UmyaSpreadsheet.column_index_from_string("A")
    assert_equal 27, UmyaSpreadsheet.column_index_from_string("aa")
    assert_equal "AA", UmyaSpreadsheet.string_from_column_index(27)
    assert_equal "B3", UmyaSpreadsheet.coordinate_from_index(2, 3)
    assert_equal [28, 12], UmyaSpreadsheet.index_from_coordinate("$AB$12")
  end

  def test_create_read_write_roundtrip_and_types
    Dir.mktmpdir do |dir|
      path = File.join(dir, "sample.xlsx")

      book = UmyaSpreadsheet.create(path) do |b|
        s = b["Sheet1"]
        s["A1"] = "Hello"
        s["B1"] = 42
        s["C1"] = 3.14
        s["D1"] = true
        s["E1"] = false
        s.set_value_string("F1", "00123")
        s.set_value("G1", "99.5")
        s.cell("H1").formula = "B1*2"
        s.cell("H1").set_formula_result_number(84)
        s.append_row(["Row2", 10, 20, nil])
      end

      assert File.exist?(path)
      assert_equal 1, book.sheet_count

      read_book = UmyaSpreadsheet.read(path)
      s = read_book["Sheet1"]
      assert_equal "Hello", s["A1"]
      assert_equal 42, s["B1"]
      assert_in_delta 3.14, s["C1"], 1e-6
      assert_equal true, s["D1"]
      assert_equal false, s["E1"]
      assert_equal "00123", s["F1"]
      assert_in_delta 99.5, s["G1"], 1e-6
      assert_equal "B1*2", s.cell("H1").formula
      assert s.cell("H1").formula?
      assert_equal "84", s.cell("H1").value
      assert_equal "Row2", s[1, 2]
      assert_equal 10, s[2, 2]
      assert_equal 20, s[3, 2]
      assert_nil s[4, 2]

      rows = s.to_a
      assert_equal 2, rows.length
      assert_equal "Hello", rows[0][0]
      assert_equal "Row2", rows[1][0]
    end
  end

  def test_bytes_roundtrip_and_light_write
    book = UmyaSpreadsheet.new_file
    sheet = book.active_sheet
    sheet["A1"] = "BytesTest"
    sheet["A2"] = 12345

    bytes = book.to_bytes
    assert_equal Encoding::ASCII_8BIT, bytes.encoding
    refute_empty bytes

    reloaded = UmyaSpreadsheet.read_bytes(bytes)
    assert_equal "BytesTest", reloaded["Sheet1"]["A1"]
    assert_equal 12345, reloaded["Sheet1"]["A2"]

    light_bytes = book.to_bytes_light
    reloaded_light = UmyaSpreadsheet.read_bytes(light_bytes)
    assert_equal "BytesTest", reloaded_light["Sheet1"]["A1"]

    Dir.mktmpdir do |dir|
      light_path = File.join(dir, "light.xlsx")
      book.write_light(light_path)
      assert File.exist?(light_path)
      assert_equal 12345, UmyaSpreadsheet.read(light_path)["Sheet1"]["A2"]
    end
  end

  def test_lazy_read_and_streaming_read
    Dir.mktmpdir do |dir|
      path = File.join(dir, "multi.xlsx")
      book = UmyaSpreadsheet.new_file
      book["Sheet1"]["A1"] = "First"
      s2 = book.new_sheet("Data")
      s2["A1"] = "Name"
      s2["B1"] = "Score"
      s2["A2"] = "Alice"
      s2["B2"] = 98.5
      book.write(path)

      lazy_book = UmyaSpreadsheet.lazy_read(path)
      assert_equal %w[Sheet1 Data], lazy_book.sheet_names
      assert_equal "Alice", lazy_book["Data"]["A2"]
      assert_in_delta 98.5, lazy_book["Data"]["B2"], 1e-6

      streamed = []
      UmyaSpreadsheet.read_sheet_by_name_stream(path, "Data") do |cell|
        streamed << [cell[:coordinate], cell[:typed_value]]
      end
      assert_equal [["A1", "Name"], ["B1", "Score"], ["A2", "Alice"], ["B2", 98.5]], streamed

      arr_stream = UmyaSpreadsheet.read_sheet_by_name_stream(path, "Data")
      assert_equal 4, arr_stream.length
    end
  end

  def test_sheet_management_and_stale_handles
    book = UmyaSpreadsheet.new_file_empty_worksheet
    assert_equal 0, book.sheet_count

    s1 = book.new_sheet("First")
    s2 = book.new_sheet("Second")
    s1["A1"] = "One"
    s2["A1"] = "Two"

    assert_equal %w[First Second], book.sheet_names

    # Rename via sheet object AND via workbook
    s1.name = "Alpha"
    assert_equal "Alpha", book[0].name
    assert_equal "One", s1["A1"]

    book.set_sheet_name(1, "Beta")
    assert_equal "Beta", s2.name
    assert_equal "Two", s2["A1"]

    # Clone sheet
    s3 = book.clone_sheet("Alpha", "Gamma")
    assert_equal "One", s3["A1"]
    s3["A1"] = "Three"
    assert_equal "One", s1["A1"]

    # Remove earlier sheet -> s2 and s3 handles must still track their own sheets!
    book.remove_sheet("Alpha")
    assert_equal %w[Beta Gamma], book.sheet_names
    assert_equal "Two", s2["A1"]
    assert_equal "Three", s3["A1"]

    # Stale handle raises UmyaSpreadsheet::Error
    err = assert_raises(UmyaSpreadsheet::Error) { s1.name }
    assert_match(/no longer exists/i, err.message)
  end

  def test_styles_fonts_fills_borders_alignment_and_dimensions
    Dir.mktmpdir do |dir|
      path = File.join(dir, "styled.xlsx")
      book = UmyaSpreadsheet.new_file
      s = book["Sheet1"]

      s["A1"] = "Header"
      style = s.style("A1")
      style.font.name = "Arial"
      style.font.size = 14.0
      style.font.bold = true
      style.font.italic = true
      style.font.strikethrough = true
      style.font.underline = :double
      style.font.color = "FFFFFFFF"
      style.background_color = "FF1F4E78"
      style.alignment.horizontal = :center
      style.alignment.vertical = :center
      style.alignment.wrap_text = true
      style.alignment.text_rotation = 45
      style.alignment.indent = 1
      style.borders.set_all(:medium)
      style.borders.bottom.border_style = :thick
      style.borders.bottom.color = "FFFF0000"

      s["B1"] = 1234.5
      s.style("B1").numbering_format.format_code = "#,##0.00"
      assert_equal "1,234.50", s.formatted_value("B1")

      # Standalone Style applied to a range
      reusable = UmyaSpreadsheet::Style.new
      reusable.font.bold = true
      reusable.fill.set_solid("FFE2EFDA")
      s.set_style_by_range("A2:C3", reusable)

      # Row and column dimensions
      s.row_dimension(1).height = 28.5
      s.column_dimension("A").width = 25.0
      s.column_dimension(2).hidden = true

      book.write(path)

      reloaded = UmyaSpreadsheet.read(path)["Sheet1"]
      rs = reloaded.style("A1")
      assert_equal "Arial", rs.font.name
      assert_in_delta 14.0, rs.font.size, 1e-6
      assert rs.font.bold?
      assert rs.font.italic?
      assert rs.font.strikethrough?
      assert_equal "double", rs.font.underline
      assert_equal "FFFFFFFF", rs.font.color
      assert_equal "FF1F4E78", rs.background_color
      assert_equal "center", rs.alignment.horizontal
      assert_equal "center", rs.alignment.vertical
      assert rs.alignment.wrap_text?
      assert_equal 45, rs.alignment.text_rotation
      assert_equal 1, rs.alignment.indent
      assert_equal "medium", rs.borders.left.border_style
      assert_equal "thick", rs.borders.bottom.border_style
      assert_equal "FFFF0000", rs.borders.bottom.color

      assert_equal "FFE2EFDA", reloaded.style("C3").background_color
      assert_in_delta 28.5, reloaded.row_dimension(1).height, 1e-6
      assert_in_delta 25.0, reloaded.column_dimension("A").width, 1e-6
      assert reloaded.column_dimension("B").hidden?
    end
  end

  def test_rich_text_hyperlinks_comments_images_tables_and_sheet_features
    Dir.mktmpdir do |dir|
      path = File.join(dir, "features.xlsx")
      book = UmyaSpreadsheet.new_file
      book.properties.title = "Quarterly Report"
      book.properties.creator = "Ruby Wrapper"
      book.properties.company = "Acme"
      book.date1904 = true

      s = book["Sheet1"]
      s["A1"] = "Title"
      s.add_merge_cells("A1:C1")
      assert_equal ["A1:C1"], s.merge_cells

      s.set_auto_filter("A2:C5")
      assert_equal "A2:C5", s.auto_filter

      s.cell("A2").set_rich_text([
        { text: "Bold ", bold: true, color: "FFFF0000" },
        { text: "Italic", italic: true, size: 12.0 }
      ])
      assert_equal "Bold Italic", s.cell("A2").value
      assert_equal 2, s.cell("A2").rich_text_runs.length

      s.cell("B2").value = "Docs"
      s.cell("B2").set_hyperlink("https://example.com", "Example site", false)
      assert_equal "https://example.com", s.cell("B2").hyperlink[:url]

      s.add_comment("C2", "Check this value", "Reviewer")
      assert s.has_comments?
      assert_equal 1, s.comments.length
      assert_equal "Check this value", s.comments[0][:text]
      assert_equal "Reviewer", s.comments[0][:author]

      png_bytes = Base64.decode64(TINY_PNG_BASE64)
      s.add_image_bytes(png_bytes, "D2", "dot.png")
      assert_equal 1, s.images.length
      assert_equal "D2", s.images[0][:coordinate]
      assert_equal png_bytes, s.images[0][:data]

      s.add_table("SalesTable", "A4:C6")
      assert_equal 1, s.tables.length
      assert_equal "SalesTable", s.tables[0][:name]
      assert_equal "A4:C6", s.tables[0][:range]

      s.tab_color = "FF00FF00"
      s.show_grid_lines = false
      s.zoom_scale = 120
      s.freeze_panes("B3")
      s.page_setup.orientation = :landscape
      s.page_setup.fit_to_page = true
      s.page_margins.left = 0.5

      book.add_defined_name("MyRange", "Sheet1!$A$2:$B$2")
      book.protect(password: "wbpass", lock_structure: true)
      s.protect("sheetpass")

      book.write(path)

      reloaded = UmyaSpreadsheet.read(path)
      assert_equal "Quarterly Report", reloaded.properties.title
      assert_equal "Ruby Wrapper", reloaded.properties.creator
      assert reloaded.date1904?
      assert reloaded.protected?
      assert_equal 1, reloaded.defined_names.length
      assert_equal "MyRange", reloaded.defined_names[0][:name]

      rs = reloaded["Sheet1"]
      assert_equal ["A1:C1"], rs.merge_cells
      assert_equal "A2:C5", rs.auto_filter
      assert_equal "Bold Italic", rs.cell("A2").value
      assert_equal "https://example.com", rs.cell("B2").hyperlink[:url]
      assert_equal "Check this value", rs.comments[0][:text]
      assert_equal 1, rs.images.length
      assert_equal "SalesTable", rs.tables[0][:name]
      assert_equal "FF00FF00", rs.tab_color
      refute rs.show_grid_lines?
      assert_equal 120, rs.zoom_scale
      assert_equal "landscape", rs.page_setup.orientation
      assert_in_delta 0.5, rs.page_margins.left, 1e-6
      assert rs.protected?
    end
  end

  def test_row_col_insert_remove_range_and_csv_and_password
    Dir.mktmpdir do |dir|
      book = UmyaSpreadsheet.new_file
      s = book["Sheet1"]
      s["A1"] = "A1"
      s["A2"] = "A2"
      s["B1"] = "B1"
      s["B2"] = "B2"

      book.insert_new_row("Sheet1", 2, 1)
      assert_equal "A2", s["A3"]
      assert_nil s["A2"]

      book.remove_row("Sheet1", 2, 1)
      assert_equal "A2", s["A2"]

      s.copy_range("A1:B2", 2, 0)
      assert_equal "A1", s["A3"]
      assert_equal "B2", s["B4"]

      csv_path = File.join(dir, "out.csv")
      book.write_csv(csv_path, encoding: :utf8, wrap_with: '"')
      csv_content = File.read(csv_path)
      assert_includes csv_content, '"A1","B1"'

      enc_path = File.join(dir, "encrypted.xlsx")
      book.write_with_password(enc_path, "secret123")
      assert File.exist?(enc_path)
      # Encrypted OLE/CFB file does not start with PK zip magic
      refute_equal "PK", File.binread(enc_path, 2)
    end
  end

  def test_value_rows_returns_only_rows_with_values_and_converts_dates
    book = UmyaSpreadsheet.new_file
    s = book["Sheet1"]
    s["A1"] = "name"
    s["C1"] = 1.5
    s["A3"] = 46113
    s.style("A3").number_format.format_code = "yyyy/mm/dd"
    s["B3"] = 46113.5
    s.style("B3").number_format.format_code = "yyyy/mm/dd hh:mm"
    s["C3"] = 46113
    s.style("C3").number_format.format_code = "[Red]#,##0"
    s.style("Z1000").background_color = "FFD9D9D9"
    s.style("D3").background_color = "FFD9D9D9"

    s2 = UmyaSpreadsheet.read_bytes(book.to_bytes)["Sheet1"]

    assert_equal [[1, ["name", nil, 1.5]], [3, [46113, 46113.5, 46113]]], s2.value_rows
    assert_equal [[1, ["name", nil, 1.5]], [3, [Date.new(2026, 4, 1), Time.utc(2026, 4, 1, 12, 0, 0), 46113]]],
                 s2.value_rows(convert_dates: true)
    assert_equal [], UmyaSpreadsheet.new_file["Sheet1"].value_rows
  end

  def test_malformed_file_raises_ruby_error_instead_of_panicking
    bytes = File.binread(File.expand_path("fixtures/truncated_cell.xlsx", __dir__))

    error = assert_raises(UmyaSpreadsheet::Error) { UmyaSpreadsheet.read_bytes(bytes) }
    assert_match(/Failed to process the spreadsheet/, error.message)
    assert_kind_of StandardError, error

    lazy_book = UmyaSpreadsheet.lazy_read_bytes(bytes)
    assert_raises(UmyaSpreadsheet::Error) { lazy_book["Sheet1"].value_rows }
  end

  def test_data_validations_add_read_and_change_sqref
    book = UmyaSpreadsheet.new_file
    book["Sheet1"].add_data_validation("C2:C100", type: :list, formula1: "list_unit")

    s = UmyaSpreadsheet.read_bytes(book.to_bytes)["Sheet1"]
    assert_equal [{ sqref: "C2:C100", type: "list", formula1: "list_unit", formula2: "", allow_blank: false }],
                 s.data_validations

    s.set_data_validation_sqref(0, "C2:C2000")
    assert_equal ["C2:C2000"], s.data_validations.map { |v| v[:sqref] }
    assert_raises(UmyaSpreadsheet::Error) { s.set_data_validation_sqref(1, "A1") }
    assert_raises(UmyaSpreadsheet::Error) { s.add_data_validation("A1", type: :unknown, formula1: "x") }
  end

  def test_conditional_formattings_change_sqref
    book = UmyaSpreadsheet.read(File.expand_path("fixtures/conditional_formatting.xlsx", __dir__))
    assert_equal ["D2:E10"], book["Sheet1"].conditional_formattings.map { |f| f[:sqref] }

    book["Sheet1"].set_conditional_formatting_sqref(0, "D2:E500")

    reread = UmyaSpreadsheet.read_bytes(book.to_bytes)["Sheet1"]
    assert_equal ["D2:E500"], reread.conditional_formattings.map { |f| f[:sqref] }
    assert_raises(UmyaSpreadsheet::Error) { reread.set_conditional_formatting_sqref(1, "A1") }
  end

  def test_style_dup_is_detached_and_comparable
    s = UmyaSpreadsheet.new_file["Sheet1"]
    s.style("A1").background_color = "FFD9D9D9"
    copied = s.style("A1").dup

    assert_equal copied, s.style("A1")
    refute_equal copied, s.style("B1")

    s.style("A1").background_color = "FFFF0000"
    assert_equal "FFD9D9D9", copied.background_color
    refute_equal copied, s.style("A1")

    s.set_style("B1", copied)
    assert_equal copied, s.style("B1")
  end

  def test_error_handling_no_panics
    book = UmyaSpreadsheet.new_file
    s = book["Sheet1"]

    assert_raises(UmyaSpreadsheet::Error) { book["Missing"] }
    assert_raises(UmyaSpreadsheet::Error) { book[99] }
    assert_raises(UmyaSpreadsheet::Error) { book.new_sheet("Sheet1") }
    assert_raises(UmyaSpreadsheet::Error) { s["INVALID"] }
    assert_raises(UmyaSpreadsheet::Error) { s[0, 1] }
    assert_raises(UmyaSpreadsheet::Error) { s.style("A1").font.color = "NOTHEX" }
    assert_raises(UmyaSpreadsheet::Error) { s.style("A1").font.size = -5 }
    assert_raises(UmyaSpreadsheet::Error) { UmyaSpreadsheet.read("/nonexistent/path/file.xlsx") }
  end
end
