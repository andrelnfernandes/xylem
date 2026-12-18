#![no_main]

libfuzzer_sys::fuzz_target!(|data: &[u8]| xylem_fm::fuzz::report_protocol(data));
