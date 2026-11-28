#[derive(Clone, Copy)]
struct Student {
    id: u32,
    score: u32,
    year: u8,
}

fn make_counter(start: u32) -> impl FnMut() -> u32 {
    let mut n = start;
    move || {
        n += 1;
        n
    }
}

fn compose<A, B, C>(f: impl Fn(A) -> B, g: impl Fn(B) -> C) -> impl Fn(A) -> C {
    move |x| g(f(x))
}

fn average(students: &[Student], year: u8) -> Option<f64> {
    let scores: Vec<u32> = students.iter().filter(|s| s.year == year).map(|s| s.score).collect();
    if scores.is_empty() {
        return None;
    }
    Some(scores.iter().sum::<u32>() as f64 / scores.len() as f64)
}

fn main() {
    let students = [
        Student { id: 1, score: 90, year: 1 },
        Student { id: 2, score: 72, year: 2 },
        Student { id: 3, score: 85, year: 1 },
        Student { id: 4, score: 64, year: 2 },
        Student { id: 5, score: 99, year: 3 },
    ];
    for year in 1..=4 {
        match average(&students, year) {
            Some(avg) => println!("year {year}: {avg}"),
            None => println!("year {year}: none"),
        }
    }
    let best = students.iter().max_by_key(|s| s.score).unwrap();
    println!("best {}", best.id);
    let evens: u32 = (1..=10).filter(|n| n % 2 == 0).map(|n| n * n).sum();
    println!("{evens}");
    let mut next = make_counter(5);
    println!("{} {} {}", next(), next(), next());
    let f = compose(|x: i32| x + 1, |x: i32| x * 10);
    println!("{}", f(4));
    let pairs: Vec<(usize, char)> = "abc".chars().enumerate().collect();
    for (i, c) in pairs.iter().rev() {
        println!("{i}{c}");
    }
    println!("{}", students.iter().any(|s| s.score > 95) && students.iter().all(|s| s.score > 60));
}
