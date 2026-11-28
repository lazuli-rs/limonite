// `[x; N]` where x is itself an array of objects (rt.js `$repeat`): every copy has its own elements, so changing one
// leaves the others as they were.
#[derive(Debug, Clone, Copy, PartialEq)]
struct P { x: i32, y: i32 }

fn main() {
    let mut g = [[P { x: 1, y: 1 }; 2]; 3];
    g[0][1].x = 5;
    g[2][0].y = 7;
    println!("{g:?}");
    let mut t = [[(P { x: 0, y: 0 }, 1u8); 2]; 2];
    t[1][1].0.x = 9;
    println!("{t:?}");
    let mut deep = [[[P { x: 2, y: 2 }; 2]; 2]; 2];
    deep[1][0][1].x = 3;
    println!("{deep:?}");
    let row = [P { x: 4, y: 4 }; 3];
    let mut grid = [row; 2];
    grid[0][2].y = 8;
    println!("{row:?} {grid:?}");
}
