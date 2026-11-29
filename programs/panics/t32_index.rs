// T32 (docs/TORTURE.md): an index out of bounds in nested indexing (Vec of arrays of slices), after in-bounds reads of the same shape
fn pick(grid: &[Vec<[u16; 3]>], r: usize, c: usize, k: usize) -> u16 { grid[r][c][k] }

fn main() {
    let grid: Vec<Vec<[u16; 3]>> = (0..3).map(|r| (0..r + 2).map(|c| [r as u16, c as u16, (r * 10 + c) as u16]).collect()).collect();
    println!("shape {:?}", grid.iter().map(Vec::len).collect::<Vec<_>>());
    for r in 0..3 { for c in 0..r + 2 { print!("{} ", pick(&grid, r, c, 2)); } }
    println!();
    let s = &grid[2][1..];
    println!("slice {:?} {:?}", s, s.get(7));
    let k = std::hint::black_box(4usize);
    println!("row 1 has {} cells; asking for cell {}", grid[1].len(), k);
    println!("{}", pick(&grid, 1, k, 0));
}
