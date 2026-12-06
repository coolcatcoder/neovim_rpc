use std::{
    env::{VarError, var},
    io::{Error as IoError, Write},
    os::unix::net::UnixStream,
    path::Path,
};

use rmp::encode::{RmpWrite, ValueWriteError, write_array_len, write_str, write_uint};

// Has to be sync when writing and reading from the stream. RMP insists.

pub trait Neovim {
    // GAT wrap maybe? Everything handle<T>? Everything just T?
    type Return<T>;

    type Writer: RmpWrite;
    type WithWriterReturn;
    fn with_writer(
        &mut self,
        f: impl FnOnce(
            &mut Self::Writer,
        ) -> Result<(), ValueWriteError<<Self::Writer as RmpWrite>::Error>>,
    ) -> Self::WithWriterReturn;

    fn method<'a>(&'a mut self, identifier: &'a str) -> NeovimMethod<'a, Self, ()> {
        NeovimMethod {
            neovim: self,
            identifier,
            arguments: (),
        }
    }

    // Supplied
    fn touch(&mut self) -> Self::WithWriterReturn {
        self.method("nvim_command")
            .arg("!touch test_file_b")
            .execute()
    }
}

pub enum Message {
    Request {
        id: u32,
        method: String,
        arguments: (),
    },
    Response {
        id: u32,
        error: Option<()>,
        result: Option<()>,
    },
}
impl Message {}

pub struct NeovimMethod<'a, N: Neovim + ?Sized, T: ArgumentRecursion> {
    neovim: &'a mut N,
    identifier: &'a str,
    arguments: T,
}
impl<'a, N: Neovim + ?Sized, T: ArgumentRecursion> NeovimMethod<'a, N, T> {
    fn arg<New: RmpSerialize>(self, new: New) -> NeovimMethod<'a, N, (New, T)> {
        NeovimMethod {
            neovim: self.neovim,
            identifier: self.identifier,
            arguments: self.arguments.append(new),
        }
    }

    fn execute(self) -> N::WithWriterReturn {
        self.neovim.with_writer(move |writer| {
            // Start array of length 4.
            write_array_len(writer, 4)?;
            // index 0: type
            write_uint(writer, 0)?;
            // index 1: msgid
            eprintln!("WARNING: msgid is always 0.");
            write_uint(writer, 0)?;
            // index 2: method
            write_str(writer, self.identifier)?;
            // index 3: params
            write_array_len(writer, T::LENGTH)?;
            self.arguments.write(writer)
        })
    }
}

trait RmpSerialize {
    fn write<W: RmpWrite>(self, writer: &mut W) -> Result<(), ValueWriteError<W::Error>>;
}
impl RmpSerialize for &str {
    fn write<W: RmpWrite>(self, writer: &mut W) -> Result<(), ValueWriteError<W::Error>> {
        write_str(writer, self)
    }
}

pub trait ArgumentRecursion: Sized {
    const LENGTH: u32;

    fn append<New>(self, new: New) -> (New, Self) {
        (new, self)
    }

    fn write<W: RmpWrite>(self, writer: &mut W) -> Result<(), ValueWriteError<W::Error>>;
}
impl<T: RmpSerialize, Previous: ArgumentRecursion> ArgumentRecursion for (T, Previous) {
    const LENGTH: u32 = 1 + Previous::LENGTH;

    fn write<W: RmpWrite>(self, writer: &mut W) -> Result<(), ValueWriteError<W::Error>> {
        self.0.write(writer)?;
        self.1.write(writer)
    }
}
// The end of the line. Denotes an empty list of arguments.
impl ArgumentRecursion for () {
    const LENGTH: u32 = 0;

    fn write<W: RmpWrite>(self, _: &mut W) -> Result<(), ValueWriteError<W::Error>> {
        Ok(())
    }
}

// pub struct NeovimOld {
//     stream: UnixStream,
// }
// impl NeovimOld {
//     pub fn connect() -> Result<Self, ConnectionError> {
//         let address = var("NVIM").map_err(ConnectionError::VarError)?;
//         let stream = UnixStream::connect(address).map_err(ConnectionError::IoError)?;
//         Ok(Self { stream })
//     }
//
//     fn method<'a>(&'a mut self, identifier: &'a str) -> NeovimMethod<'a, ()> {
//         NeovimMethod {
//             neovim: self,
//             identifier,
//             arguments: (),
//         }
//     }
//
//     pub fn testing(&mut self) {
//         write_array_len(&mut self.stream, 4).unwrap();
//
//         let mut wrong = NeovimOld::connect().unwrap();
//         wrong.testing_better();
//         //write_nil(&mut wrong.stream).unwrap();
//
//         write_uint(&mut self.stream, 0).unwrap();
//         write_uint(&mut self.stream, 0).unwrap();
//         write_str(&mut self.stream, "nvim_command").unwrap();
//         write_array_len(&mut self.stream, 1).unwrap();
//         write_str(&mut self.stream, "!touch test_file_a").unwrap();
//     }
//
//     pub fn testing_better(&mut self) {
//         self.method("nvim_command")
//             .arg("!touch test_file_b")
//             .execute()
//             .unwrap();
//     }
// }

#[derive(Debug)]
pub enum ConnectionError {
    VarError(VarError),
    IoError(IoError),
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Simple(UnixStream);
    impl Neovim for Simple {
        type Return<T> = T;

        type Writer = UnixStream;
        type WithWriterReturn = Result<(), ValueWriteError<<Self::Writer as RmpWrite>::Error>>;
        fn with_writer(
            &mut self,
            f: impl FnOnce(
                &mut Self::Writer,
            )
                -> Result<(), ValueWriteError<<Self::Writer as RmpWrite>::Error>>,
        ) -> Self::WithWriterReturn {
            f(&mut self.0)
        }
    }

    #[test]
    fn connection() {
        let address = var("NVIM").unwrap();
        let stream = UnixStream::connect(address).unwrap();
        let mut neovim = Simple(stream);

        neovim.touch().unwrap();

        //let mut neovim = NeovimOld::connect().unwrap();

        //neovim.testing();

        //let mut neovim_two = Neovim::connect().unwrap();

        //neovim.testing_better();

        //neovim.testing_reading();
        //neovim_two.testing_reading();
    }
}

// async fn tester() {}
// fn other() {
//     let mut tester = pin!(tester());
//     let () = loop {
//         let tester = tester.as_mut();
//         if let Poll::Ready(()) = tester.poll(&mut std::task::Context::from_waker(Waker::noop())) {
//             break;
//         }
//     };
// }

// Make a trait with an associated type. GAT. That type can be a future for async, or just T for
// non-async. All functions wrap their return in the GAT. Something Something.
