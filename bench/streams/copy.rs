use std::io::*;
fn main(){let mut i=stdin().lock();let mut o=std::fs::File::from(std::os::fd::OwnedFd::from(std::os::fd::AsFd::as_fd(&stdout()).try_clone_to_owned().unwrap()));let mut b=vec![0u8;65536];loop{let n=i.read(&mut b).unwrap();if n==0{break}o.write_all(&b[..n]).unwrap()}}
