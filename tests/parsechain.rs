// time's RFC 3339 offset parser: a sign, two digits as a ParsedItem, filter, a signed map, then consume_value into a
// setter — through Option combinators and closures
#[derive(Debug)]
struct ParsedItem<'a, T>(&'a [u8], T);
impl<'a, T> ParsedItem<'a, T> {
    #[inline] fn map<U>(self, f: impl FnOnce(T) -> U) -> ParsedItem<'a, U> { ParsedItem(self.0, f(self.1)) }
    #[inline] fn consume_value(self, f: impl FnOnce(T) -> Option<()>) -> Option<&'a [u8]> { f(self.1)?; Some(self.0) }
    #[inline] fn filter(self, f: impl FnOnce(&T) -> bool) -> Option<Self> { f(&self.1).then_some(self) }
}
enum Sign { Negative, Positive }
const fn sign(input: &[u8]) -> Option<ParsedItem<'_, Sign>> {
    match input { [b'-', r @ ..] => Some(ParsedItem(r, Sign::Negative)), [b'+', r @ ..] => Some(ParsedItem(r, Sign::Positive)), _ => None }
}
const fn two(input: &[u8]) -> Option<ParsedItem<'_, u8>> {
    match input { [a @ b'0'..=b'9', b @ b'0'..=b'9', r @ ..] => { let a = *a - b'0'; let b = *b - b'0'; Some(ParsedItem(r, a * 10 + b)) } _ => None }
}
#[derive(Default, Debug)]
struct Parsed { offset_hour: Option<i8>, offset_minute: Option<i8> }
impl Parsed {
    fn set_offset_hour(&mut self, v: i8) -> Option<()> { if (-25..=25).contains(&v) { self.offset_hour = Some(v); Some(()) } else { None } }
    fn set_offset_minute(&mut self, v: i8) -> Option<()> { if (-59..=59).contains(&v) { self.offset_minute = Some(v); Some(()) } else { None } }
}
#[inline(never)]
fn offset<'a>(input: &'a [u8], parsed: &mut Parsed) -> Result<&'a [u8], &'static str> {
    let ParsedItem(input, s) = sign(input).ok_or("offset hour")?;
    let input = two(input)
        .and_then(|item| {
            item.filter(|&h| h <= 23)?
                .map(|h| match s { Sign::Negative => -(h.cast_signed()), Sign::Positive => h.cast_signed() })
                .consume_value(|v| parsed.set_offset_hour(v))
        })
        .ok_or("offset hour")?;
    let input = input.strip_prefix(b":").ok_or("colon")?;
    let input = two(input)
        .and_then(|item| item.map(|m| match s { Sign::Negative => -(m.cast_signed()), Sign::Positive => m.cast_signed() }).consume_value(|v| parsed.set_offset_minute(v)))
        .ok_or("offset minute")?;
    Ok(input)
}
fn main() {
    for s in ["+01:02", "-01:02", "-00:01", "+23:59", "+24:00", "x01:02", "+1:02"] {
        let mut p = Parsed::default();
        println!("{s}: {:?} {:?}", offset(s.as_bytes(), &mut p), p);
    }
}
