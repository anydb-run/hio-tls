[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![ინგლისური](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![მარტივი ჩინური](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

დინამიკური სერტიფიკატების ქეშსა და ქვედა დონის შენახვას შორის სერტიფიკატების ჩატვირთვის კონტრაქტი.

ეს crate განსაზღვრავს, რას ითხოვს ქეში შენახვისგან და რას აბრუნებს ვადაგადაცილებული სერტიფიკატის ჩანაწერის შემთხვევაში. იგი მხოლოდ სტანდარტულ ბიბლიოთეკაზეა დამოკიდებული; მონაცემთა ბაზის, Redis-ის, S3-ის ან ACME-ის ადაპტერებს ამ კონტრაქტის განსახორციელებლად არ სჭირდებათ TLS სტეკის ან hio რუნტაიმის ჩართვა.

## ტიპები

- `CertBundle` შეიცავს კოდირებულ სერტიფიკატების ჯაჭვსა და კერძო გასაღებს; მისი შექმნა შესაძლებელია PEM ტექსტით ან თითო სერტიფიკატის ცალკე DER ფორმატში; `with_scope` განსაზღვრავს მასპინძელ სახელებს, რომლებზეც სერტიფიკატი ვრცელდება.
- `CertScope`-ში `Exact` ნიშნავს მოთხოვნილ ზუსტ მასპინძელს, `Wildcard` — მოთხოვნისგან გამოყვანილ ვილდკარდულ დომენის ქვეშ არსებულ ყველა ერთდონიან ქვედომენს, `Default` — ნებისმიერ მასპინძელს, მათ შორის კლიენტებს, რომლებმაც SNI არ გამოუგზავნიათ.
- `ExpiredCert` აბრუნებს ვადაგადაცილებული სერტიფიკატის ჩატვირთვის მასპინძელს, `not_after` დროსა და საბოლოო სერტიფიკატის DER-ის SHA-256 ჰეშს; შენახვამ ამ მონაცემების საფუძველზე შეიძლება პირობითი წაშლა, რათა არ წაიშალოს სხვა ბირთვის მიერ ახლახან განახლებული ახალი სერტიფიკატი.
- `CertLoader` ჩატვირთავს სერტიფიკატებს არჩევითი მასპინძლის მიხედვით და წაშლის ვადაგადაცილებულ სერტიფიკატებს; ორივე მეთოდი უბრუნებს `Send` შეზღუდვის გარეშე ნატურალურ future-ს, რაც შეესაბამება ბირთვს-თითოეულ რუნტაიმს.

ცარიელი შედეგი ნათელი უარყოფითი პასუხია და მოკლევადიანად ქეშდება; შეცდომა წარმოადგენს მომენტალურ ჩავარდნას და უფრო ადრე ხელახლა სცდება.

## გამოყენება

შემდეგი მაგალითი შეესაბამება `examples/file_loader.rs`-ს.

```rust
//! მასპინძლის სახელით დასახელებული კატალოგიდან სერტიფიკატისა და კერძო გასაღების ჩატვირთვა.
//!
//! ადაპტერი აჩვენებს ორ მოწოდებას, რომლებიც შენახვამ უნდა განახორციელოს: ქეშის გამორჩევად `<host>.crt`-ის წაკითხვა და
//! `<host>.key`-ის; ქეშში არსებული სერტიფიკატის ვადაგადაცილებასთან ერთად ამ ორი ფაილის წაშლა. აქ მოცემული future-ები რუნტაიმის გარეშეც
//! დასრულდება; მაგალითი მათ მუშაობას მინიმალური გამოკითხვის ციკლით ახორციელებს.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// მასპინძლის სახელებზე დაფუძნებული კატალოგური სერტიფიკატების შენახვა.
struct FileLoader {
  /// PEM ფაილების შესანახი ფესვის კატალოგი.
  dir: PathBuf,
}

impl FileLoader {
  /// `dir`-ის გამოყენება სერტიფიკატების ფესვის კატალოგად.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// მასპინძელ `host`-ისა და გაფართოების შესაბამისი ფაილის გზა.
  fn path_of(&self, host: &str, ext: &str) -> PathBuf {
    self.dir.join(format!("{host}.{ext}"))
  }
}

impl CertLoader for FileLoader {
  type Err = io::Error;

  fn load(
    &self,
    host: Option<&str>,
  ) -> impl Future<Output = Result<Option<CertBundle>, io::Error>> {
    let Some(host) = host else {
      return ready(Ok(None));
    };
    let chain = fs::read_to_string(self.path_of(host, "crt"));
    let key = fs::read_to_string(self.path_of(host, "key"));
    ready(match (chain, key) {
      (Ok(chain), Ok(key)) => Ok(Some(CertBundle::pem(chain, key))),
      (Err(err), _) | (_, Err(err)) if err.kind() == io::ErrorKind::NotFound => Ok(None),
      (Err(err), _) | (_, Err(err)) => Err(err),
    })
  }

  fn remove(&self, cert: &ExpiredCert<'_>) -> impl Future<Output = Result<(), io::Error>> {
    let Some(host) = cert.host else {
      return ready(Ok(()));
    };
    // თუ ფაილი უკვე არ არსებობს, წაშლა დასრულდულად ითვლება; სხვა შეცდომები ქეშს გადაეცემა.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// თუ ფაილი უკვე არ არსებობს, წაშლა დასრულდულად ითვლება.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// დაუყოვნებლივ მზადყოფნის მქონე future-ს მისი დასრულებამდე ახორციელებს.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

fn main() -> io::Result<()> {
  let loader = FileLoader::new("certs");
  // თუ კატალოგში ეს მასპინძელი არ არის, ჩატვირთვა უბრუნებს `Ok(None)`-ს.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // ვადაგადაცილებულობის შესახებ შეტყობინება წაშლის ამ მასპინძლისთვის ქეშში ჩატვირთულ სერტიფიკატსა და კერძო გასაღებს.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
