# frozen_string_literal: true

require "date"
require_relative "umya_spreadsheet/version"
require "umya_spreadsheet/umya_spreadsheet"

module UmyaSpreadsheet
  class << self
    # Opens an existing .xlsx/.xlsm file.
    # When +lazy: true+ is passed, worksheets are loaded on demand.
    # If a block is given, yields the workbook and returns the block's value.
    def open(path, lazy: false)
      book = lazy ? lazy_read(path.to_s) : read(path.to_s)
      block_given? ? yield(book) : book
    end

    # Creates a new workbook (with a default "Sheet1").
    # If a block is given, yields the workbook. If +path+ is provided, writes it out.
    def create(path = nil)
      book = new_file
      yield(book) if block_given?
      book.write(path.to_s) if path
      book
    end
  end

  class Workbook
    def self.open(path, lazy: false, &block)
      UmyaSpreadsheet.open(path, lazy: lazy, &block)
    end

    def each_sheet(&block)
      return enum_for(:each_sheet) unless block_given?

      sheets.each(&block)
      self
    end
  end

  class Worksheet
    def each_cell(&block)
      return enum_for(:each_cell) unless block_given?

      cells.each(&block)
      self
    end

    # Appends an array of Ruby values as a new row (or at +row:+ / +start_col:+).
    def append_row(values, row: nil, start_col: 1)
      target_row = row || (highest_row + 1)
      values.each_with_index do |val, idx|
        self[start_col + idx, target_row] = val
      end
      target_row
    end

    # Returns typed cell values of the rows that have at least one value, in a single native call:
    #   [[row_number, [value_of_A, value_of_B, ...]], ...]
    # Rows are 1-based and sorted. Each values array ends at the last column with a value and
    # empty cells are nil, so formatting-only cells do not make the result larger.
    # With +convert_dates: true+, numeric cells formatted as dates are returned as Date
    # (or Time in UTC when they have a time part).
    def value_rows(convert_dates: false)
      native_value_rows(convert_dates)
    end

    # Adds a data validation (e.g. a dropdown list) to +sqref+ ("A2:A100", space separated for multiple ranges).
    def add_data_validation(sqref, type:, formula1:, allow_blank: false)
      native_add_data_validation(sqref.to_s, type.to_s, formula1.to_s, allow_blank)
    end

    # Iterates over rows 1..highest_row yielding arrays of typed cell values.
    def each_row(min_row: 1, max_row: nil, min_col: 1, max_col: nil)
      return enum_for(:each_row, min_row: min_row, max_row: max_row, min_col: min_col, max_col: max_col) unless block_given?

      last_row = max_row || highest_row
      last_col = max_col || highest_column
      return self if last_row < min_row || last_col < min_col

      (min_row..last_row).each do |r|
        yield (min_col..last_col).map { |c| self[c, r] }
      end
      self
    end

    # Returns a 2D Array of typed cell values covering 1..highest_row x 1..highest_column.
    def to_a
      each_row.to_a
    end
  end
end
