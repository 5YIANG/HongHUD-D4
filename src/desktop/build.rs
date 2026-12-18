#[path = "../build-support/windows_brand.rs"]
mod windows_brand;

fn main() {
    windows_brand::embed();
}
