mod inventory;
use anyhow::{Context, Result};
use inventory::{Error, Inventory};
use semver::{Version, VersionReq};

fn parse(s: &str) -> Result<Version> {
    Version::parse(s).with_context(|| format!("bad version {s:?}"))
}

fn main() -> Result<()> {
    let req = VersionReq::parse(">=1.2, <2")?;
    for v in ["1.2.0", "1.9.9-rc.1", "2.0.0", "x"] {
        match parse(v) {
            Ok(v) => println!("{v}: {}", req.matches(&v)),
            Err(e) => println!("{e:#}"),
        }
    }
    let mut inv = Inventory::default();
    inv.add("bolt", 10);
    inv.add("nut", 3);
    println!("{:?}", inv.take("nut", 5));
    match inv.take("gear", 1) {
        Err(e @ Error::Unknown(_)) => println!("{e}"),
        other => println!("{other:?}"),
    }
    println!("{}", inv.report());
    let mut b = itoa::Buffer::new();
    println!("{}", b.format(-1234567890123i64));
    let sv: smallvec::SmallVec<[u8; 4]> = (0..6).collect();
    println!("{sv:?} {}", sv.spilled());
    parse("1.0").map(|_| ())
}
