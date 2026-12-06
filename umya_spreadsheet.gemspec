# frozen_string_literal: true

require_relative "lib/umya_spreadsheet/version"

Gem::Specification.new do |spec|
  spec.name = "umya_spreadsheet"
  spec.version = UmyaSpreadsheet::VERSION
  spec.authors = ["takuya"]
  spec.email = ["takuya@example.com"]

  spec.summary = "Ruby bindings for the umya-spreadsheet Rust crate (v3.1.1)"
  spec.description = "Fast, pure-Rust .xlsx/.xlsm spreadsheet reader and writer for Ruby, powered by umya-spreadsheet 3.1.1 and Magnus."
  spec.homepage = "https://github.com/takuya/umya-spreadsheet-ruby"
  spec.license = "MIT"
  spec.required_ruby_version = ">= 3.1.0"
  spec.required_rubygems_version = ">= 3.4.0"

  spec.metadata["homepage_uri"] = spec.homepage
  spec.metadata["source_code_uri"] = spec.homepage

  spec.files = (
    Dir.glob("{lib,ext}/**/*").reject do |f|
      File.directory?(f) ||
        f.start_with?("ext/umya_spreadsheet/target") ||
        f.end_with?(".so", ".bundle", ".dll", ".dylib")
    end + %w[Cargo.toml Cargo.lock README.md LICENSE.txt]
  ).select { |f| File.exist?(f) }.uniq

  spec.require_paths = ["lib"]
  spec.extensions = ["ext/umya_spreadsheet/Cargo.toml"]
end
