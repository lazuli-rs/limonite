// environment variables: set, read back, listed, removed (under Node they are process.env)
use std::env;

fn main() {
    println!("{:?}", env::var("LIMONITE_SURELY_NOT_SET_42"));
    unsafe { env::set_var("LIMONITE_TEST_VAR", "one two") };
    println!("{:?}", env::var("LIMONITE_TEST_VAR"));
    println!("{}", env::vars().any(|(k, v)| k == "LIMONITE_TEST_VAR" && v == "one two"));
    println!("{}", env::vars_os().count() > 0);
    unsafe { env::remove_var("LIMONITE_TEST_VAR") };
    println!("{:?} {}", env::var("LIMONITE_TEST_VAR"), env::vars().any(|(k, _)| k == "LIMONITE_TEST_VAR"));
}
