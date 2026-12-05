use std::fmt::{self, Write};

pub struct CounterWriter<'a> {
    buf: &'a mut [u8],
    pos: usize, // tracks how many bytes have been written
}

impl<'a> fmt::Write for CounterWriter<'a> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let bytes = s.as_bytes();
        if self.pos + bytes.len() > self.buf.len() {
            return Err(fmt::Error); // buffer overflow
        }
        self.buf[self.pos..self.pos + bytes.len()].copy_from_slice(bytes);
        self.pos += bytes.len();
        Ok(())
    }
}

pub fn u32_to_str(num: u32, buffer: &mut [u8; 11]) -> &str {
    fmt_write_to_buffer(buffer, |writer| write!(writer, "{num}").expect("write u32"))
}
pub fn i32_to_str(num: i32, buffer: &mut [u8; 11]) -> &str {
    fmt_write_to_buffer(buffer, |writer| write!(writer, "{num}").expect("write i32"))
}
pub fn fmt_write_to_buffer(buffer: &mut [u8], fmt: impl FnOnce(&mut CounterWriter)) -> &str {
    let mut writer = CounterWriter {
        buf: buffer,
        pos: 0,
    };

    fmt(&mut writer);

    let pos = writer.pos;

    str::from_utf8(&buffer[0..pos]).expect("valid utf8 bytes")
}
