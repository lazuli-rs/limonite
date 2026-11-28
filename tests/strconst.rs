// A long string constant (with line continuations, CRLF and non-ASCII text) read byte by byte, by char and whole.
const TEXT: &str = "\r\n\
                    Hello there!  How're you doing?\r\n\
                    こんにちは！元気ですか？\r\n\
                    tail";
fn main() {
    let b: Vec<u8> = TEXT.bytes().collect();
    println!("{} {:?} {:?}", b.len(), &b[..6], &b[b.len() - 4..]);
    println!("{:?}", TEXT.chars().take(4).collect::<String>());
    for (x, y) in TEXT.bytes().zip(TEXT.bytes().skip(1)).take(3) { print!("{x},{y} ") }
    println!();
    println!("{}", TEXT.len());
}
