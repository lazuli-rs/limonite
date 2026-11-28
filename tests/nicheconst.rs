// Constants of an enum whose variants hold references, boxes and enums with uninhabited variants (chrono's
// format::Item): the variant is encoded in a niche of another field, and the other bytes are uninitialized.
#[derive(Clone, Copy, Debug, PartialEq)] enum Void {}
#[derive(Clone, Debug, PartialEq)] struct Hidden { _v: Void }
#[derive(Clone, Debug, PartialEq)] enum Pad { None, Zero, Space }
#[derive(Clone, Debug, PartialEq)] enum Numeric { Year, Month, Day, Hour, Minute, Nanosecond, Internal(Hidden) }
#[derive(Clone, Debug, PartialEq)] enum Fixed { ShortMonthName, LongMonthName, Nanosecond3, TimezoneOffset, Internal(Hidden) }
#[derive(Clone, Debug, PartialEq)]
enum Item<'a> { Literal(&'a str), OwnedLiteral(Box<str>), Space(&'a str), OwnedSpace(Box<str>), Numeric(Numeric, Pad), Fixed(Fixed), Error }

const YMD: &[Item<'static>] = &[Item::Numeric(Numeric::Year, Pad::Zero), Item::Literal("-"), Item::Numeric(Numeric::Month, Pad::Zero), Item::Space(" "), Item::Fixed(Fixed::LongMonthName), Item::Error];
static ONE: Item<'static> = Item::Fixed(Fixed::Nanosecond3);

fn pick(c: char) -> &'static [Item<'static>] {
    const D: &[Item<'static>] = &[Item::Numeric(Numeric::Day, Pad::Space)];
    const H: &[Item<'static>] = &[Item::Numeric(Numeric::Hour, Pad::None), Item::Literal(":"), Item::Numeric(Numeric::Minute, Pad::Zero)];
    match c { 'd' => D, 'H' => H, _ => &[] }
}

fn main() {
    println!("{YMD:?}");
    println!("{ONE:?} {:?} {:?}", pick('d'), pick('H'));
    let owned = Item::OwnedLiteral("own".into());
    println!("{owned:?} {}", YMD.iter().filter(|i| matches!(i, Item::Numeric(..))).count());
    println!("{}", YMD[0] == Item::Numeric(Numeric::Year, Pad::Zero));
}
