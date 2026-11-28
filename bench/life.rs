#[derive(Clone, Copy, PartialEq)]
enum Cell {
    Dead,
    Alive,
}

struct World {
    width: usize,
    height: usize,
    cells: Vec<Cell>,
}

impl World {
    fn new(rows: &[&str]) -> World {
        let width = rows[0].len();
        let mut cells = Vec::with_capacity(width * rows.len());
        for row in rows {
            for b in row.bytes() {
                cells.push(if b == b'#' { Cell::Alive } else { Cell::Dead });
            }
        }
        World { width, height: rows.len(), cells }
    }

    fn neighbors(&self, x: usize, y: usize) -> u32 {
        let mut n = 0;
        for dy in [self.height - 1, 0, 1] {
            for dx in [self.width - 1, 0, 1] {
                if dx == 0 && dy == 0 {
                    continue;
                }
                let (nx, ny) = ((x + dx) % self.width, (y + dy) % self.height);
                if self.cells[ny * self.width + nx] == Cell::Alive {
                    n += 1;
                }
            }
        }
        n
    }

    fn step(&mut self) {
        let mut next = self.cells.clone();
        for y in 0..self.height {
            for x in 0..self.width {
                let i = y * self.width + x;
                next[i] = match (self.cells[i], self.neighbors(x, y)) {
                    (Cell::Alive, 2) | (_, 3) => Cell::Alive,
                    _ => Cell::Dead,
                };
            }
        }
        self.cells = next;
    }

    fn print(&self) {
        for row in self.cells.chunks(self.width) {
            let line: String = row.iter().map(|c| if *c == Cell::Alive { '#' } else { '.' }).collect();
            println!("{line}");
        }
    }
}

fn main() { let rows: Vec<String> = (0..64).map(|y| (0..64).map(|x| if (x * 7 + y * 13) % 5 == 0 { '#' } else { '.' }).collect()).collect(); let refs: Vec<&str> = rows.iter().map(|s| s.as_str()).collect(); let mut w = World::new(&refs); for _ in 0..600 { w.step(); } println!("{}", w.cells.iter().filter(|c| **c == Cell::Alive).count()); }
