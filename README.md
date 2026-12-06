# UmyaSpreadsheet (Ruby)

Ruby bindings for the pure-Rust [`umya-spreadsheet`](https://crates.io/crates/umya-spreadsheet/3.1.1) (`3.1.1`) crate, built with [Magnus](https://crates.io/crates/magnus).

## Requirements

- Ruby >= 3.1 (RubyGems >= 3.4)
- Rust toolchain (`cargo`, `rustc` >= 1.89)

## Build & Test

```bash
bundle exec rake compile
bundle exec rake test
```

## Usage

### Creating & Writing a Workbook

```ruby
require "umya_spreadsheet"

book = UmyaSpreadsheet.new_file
sheet = book["Sheet1"]

sheet["A1"] = "Item"
sheet["B1"] = "Price"
sheet["C1"] = "Qty"
sheet["D1"] = "Total"

sheet.append_row(["Apple", 120, 3, nil])
sheet.cell("D2").formula = "B2*C2"
sheet.cell("D2").set_formula_result_number(360)

# Styling
header_style = UmyaSpreadsheet::Style.new
header_style.font.bold = true
header_style.font.color = "FFFFFFFF"
header_style.background_color = "FF2F5597"
header_style.alignment.horizontal = :center
sheet.set_style_by_range("A1:D1", header_style)

sheet.style("B2:D2") rescue nil
sheet.style("B2").numbering_format.format_code = "#,##0"
sheet.column_dimension("A").width = 20.0
sheet.freeze_panes("A2")

book.write("output.xlsx")
```

### Reading & Lazy Reading

```ruby
# Standard read
book = UmyaSpreadsheet.read("output.xlsx")
sheet = book["Sheet1"]
puts sheet["A2"]            # => "Apple"
p sheet.to_a                # => [["Item", "Price", "Qty", "Total"], ["Apple", 120, 3, 360]]

# Lazy read (deserializes sheets on demand)
book = UmyaSpreadsheet.lazy_read("large.xlsx")
puts book.sheet_names
puts book["Sheet1"]["A1"]

# Streaming read (yields one cell hash at a time without loading whole sheet)
UmyaSpreadsheet.read_sheet_by_name_stream("large.xlsx", "Sheet1") do |cell|
  puts "#{cell[:coordinate]}: #{cell[:typed_value]}"
end
```

### In-memory Bytes, Password Protection & CSV Export

```ruby
bytes = book.to_bytes
book2 = UmyaSpreadsheet.read_bytes(bytes)

book.write_with_password("encrypted.xlsx", "secret")
book.write_csv("export.csv", encoding: :utf8, trim: true)
```

## License

MIT
