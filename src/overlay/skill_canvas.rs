// Same planner projection and rounding as src/desktop/web/read_build.js.
pub fn projected(x: f64, y: f64) -> [f64; 2] {
    let x = x * 0.1299629623 + 1277.46;
    let y = y * 0.2437424455 + 2558.42;
    [(x * 10.).round() / 10., (y * 10.).round() / 10.]
}
