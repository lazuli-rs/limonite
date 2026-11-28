trait Shape {
    fn area(&self) -> f64;
    fn name(&self) -> &str;
    fn scale(&mut self, by: f64);
    fn describe(&self) -> String {
        format!("{} with area {:.2}", self.name(), self.area())
    }
}

struct Circle {
    r: f64,
}

struct Rect {
    w: f64,
    h: f64,
}

impl Shape for Circle {
    fn area(&self) -> f64 {
        std::f64::consts::PI * self.r * self.r
    }
    fn name(&self) -> &str {
        "circle"
    }
    fn scale(&mut self, by: f64) {
        self.r *= by;
    }
}

impl Shape for Rect {
    fn area(&self) -> f64 {
        self.w * self.h
    }
    fn name(&self) -> &str {
        if self.w == self.h { "square" } else { "rect" }
    }
    fn scale(&mut self, by: f64) {
        self.w *= by;
        self.h *= by;
    }
}

fn main() {
    let mut shapes: Vec<Box<dyn Shape>> =
        vec![Box::new(Circle { r: 1.5 }), Box::new(Rect { w: 2.0, h: 3.0 }), Box::new(Rect { w: 4.0, h: 4.0 })];
    for s in &shapes {
        println!("{}", s.describe());
    }
    for s in shapes.iter_mut() {
        s.scale(2.0);
    }
    let total: f64 = shapes.iter().map(|s| s.area()).sum();
    println!("{total:.3}");
}
