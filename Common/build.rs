macro_rules! p {
    ($($tokens: tt)*) => {
        println!("{}", format!($($tokens)*))
    }
}

fn main() {
    p!("-- a common library was built");
}
