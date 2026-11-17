//! Prints the numbers of the probe, to be compared with those of the WebAssembly module.
fn main() {
    for (index, (name, value)) in probe_geometry::results().iter().enumerate() {
        println!("{index} {name} {value:?}");
    }
}
