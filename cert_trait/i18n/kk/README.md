[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![Қытайша (жеңілдетілген)](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

Динамикалық сертификат кэші мен төменгі деңгейлі сақтау арасындағы сертификат жүктеу келісімі.

Бұл crate кэштің сақтаудан нені сұрайтынын және сертификат жазбаларының мерзімі өткеннен кейін нені хабарлайтынын анықтайды. Ол тек стандартты кітапханаға тәуелді; дерекқор, Redis, S3 немесе ACME адаптерлері бұл келісімді TLS стекасын немесе hio іске қосу жүйесін енгізбей-ақ жүзеге асыра алады.

## Түрлер

- `CertBundle` кодталған сертификат тізбегін мен жеке кілтті қамтиды; оны PEM мәтіні немесе әр жазбада бір DER сертификаты арқылы құруға болады; `with_scope` сертификаттың қамтитын хост атауларын белгілейді.
- `CertScope`-тағы `Exact` сұралған дәл хостты, `Wildcard` сұраудан шығарылған жалпы домен аясындағы барлық бір деңгейлі ішкі домендерді, ал `Default` кез келген хостты, соның ішінде SNI жібермеген клиенттерді білдіреді.
- `ExpiredCert` мерзімі өткен сертификатты жүктеген хостты, `not_after` сәтін және жапырақ сертификатының DER деректерінің SHA-256 хэшін хабарлайды; сақтау осы шарттар негізінде жазбаларды шартты түрде жоя алады, сондықтан басқа ядрода жаңа жаңартылған сертификат қателесіп жойылмайды.
- `CertLoader` таңдаулы хост бойынша сертификаттарды жүктеп, мерзімі өткен сертификаттарды жояды; екі әдіс те `Send` шектеуісіз нативті future қайтарады, бұл ядроға арналған жетектер жүйесіне сәйкес келеді.

Бос нәтиже — нақты теріс жауап, ол қысқа мерзімге кэштеледі; қателер уақытша сәтсіздік болып саналады және тезірек қайталамаға жіберіледі.

## Қолдану

Төмендегі мысал `examples/file_loader.rs` файлына сәйкес келеді.

```rust
//! Хост атауы бойынша аталған каталогтан бір сертификат пен жеке кілтті жүктеу.
//!
//! Адаптер сақтаудың орындауы қажет екі шақыруын көрсетеді: кэштен таптырмағанда `<host>.crt` және
//! `<host>.key` файлдарын оқу, кэштелген сертификаттың мерзімі өткен кезде осы екі файлды жою. Мұндағы future іске қосу жүйесінсіз де
//! аяқталады, мысалда оларды іске қосу үшін ең қарапайым сұраныс циклі қолданылады.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// Хост атауын кілт ретінде пайдаланатын каталогтағы сертификаттар сақтауы.
struct FileLoader {
  /// PEM файлдары сақталатын түбір каталог.
  dir: PathBuf,
}

impl FileLoader {
  /// `dir` каталогын сертификаттардың түбір каталогы ретінде пайдалану.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// `host` хосты мен кеңейтімге сәйкес келет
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
    // Файл болмаса, жою аяқталды деп есептеледі; басқа қателер кэш арқылы өңделеді.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// Файл болмаса, жою аяқталды деп есептеледі.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// Дереу дайын болатын future-ді аяқталғанша іске қосады.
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
  // Каталогта осы хост болмаса, жүктеу `Ok(None)` қайтарады.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // Мерзімі өткен жауап кэштелген осы хост үшін жүктелген сертификат пен жеке кілтті жояды.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
