# frozen_string_literal: true

require "bundler/gem_tasks"
require "minitest/test_task"
require "fileutils"
require "rbconfig"

desc "Compile the Rust native extension"
task :compile do
  sh "cargo", "build", "--release", "--locked"
  dlext = RbConfig::MAKEFILE_CONFIG["DLEXT"]
  soext = RbConfig::CONFIG["SOEXT"]
  prefix = soext == "dll" ? "" : "lib"
  built = File.join("target", "release", "#{prefix}umya_spreadsheet.#{soext}")
  raise "Built library not found at #{built}" unless File.exist?(built)

  dest_dir = File.join("lib", "umya_spreadsheet")
  FileUtils.mkdir_p(dest_dir)
  FileUtils.cp(built, File.join(dest_dir, "umya_spreadsheet.#{dlext}"))
end

desc "Clean Rust build artifacts and compiled extension"
task :clobber do
  FileUtils.rm_rf("target")
  FileUtils.rm_rf("pkg")
  Dir.glob("lib/umya_spreadsheet/*.{so,bundle,dll,dylib}").each { |f| FileUtils.rm_f(f) }
end

Minitest::TestTask.create do |t|
  t.libs << "test"
  t.libs << "lib"
  t.test_globs = ["test/**/*_test.rb"]
end

task test: :compile
task build: :compile
task default: :test
