[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![ອັງກິດ](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/README.md) [![ຈີນແບບງ່າຍ](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md)

# hio_cert_trait

ສັນຍາໂຄງການໂຫຼດໂຄງສັນຍາລັກລະຫວ່າງການເກັບໂຕ່ໄດ້ນາມິກຂອງໂຄງສັນຍາລັກ ແລະ ບ່ອນເກັບຂໍ້ມູນຊັ້ນລຸ່ມ.

crate ນີ້ກຳນົດວ່າການເກັບໂຕ່ຈະຂໍຫຍັງຈາກບ່ອນເກັບຂໍ້ມູນ ແລະ ຈະສົ່ງຄືນຫຍັງຫຼັງຈາກບັນທຶກໂຄງສັນຍາລັກໝົດອາຍຸ. ມັນອາໄສພຽງແຕ່ຫ້ອງປະກອບມາດຕະຖານ; ຕົວເຊື່ອມຕໍ່ກັບຖານຂໍ້ມູນ, Redis, S3 ຫຼື ACME ສາມາດປະຕິບັດສັນຍາໂຄງການນີ້ໄດ້ໂດຍບໍ່ຈຳເປັນຕ້ອງນຳເຂົ້າສະຕັກ TLS ຫຼື runtime ຂອງ hio.

## ປະເພດ

- `CertBundle` ບັນຈຸເຊັນໄຊໂຄງສັນຍາລັກທີ່ເຂົ້າລະຫັດແລ້ວ ແລະ ກະແຈສ່ວນຕົວ, ເຊິ່ງສາມາດສ້າງຈາກຂໍ້ຄວາມ PEM ຫຼື ໂຄງສັນຍາລັກ DER ໜຶ່ງອັນຕໍ່ໜຶ່ງໄດ້; `with_scope` ຄຳເກນຊື່ເຮັດໄຮ້ທີ່ທີ່ໂຄງສັນຍາລັກນັ້ນຄອບຄຸມ.
- `CertScope` ມີ `Exact` ທີ່ໝາຍເຖິງເຮັດໄຮ້ທີ່ແມ່ນຍຳຕາມທີ່ຮ້ອງຂໍ, `Wildcard` ທີ່ໝາຍເຖິງໂດເມນຍ່ອຍຊັ້ນດຽວທັງໝົດພາຍໃຕ້ໂດເມນກວ້າງທີ່ສະຫຼຸບໄດ້ຈາກການຮ້ອງຂໍ, ແລະ `Default` ທີ່ໝາຍເຖິງເຮັດໄຮ້ທີ່ໃດໆ, ລວມທັງລູກຄ້າທີ່ບໍ່ໄດ້ສົ່ງ SNI.
- `ExpiredCert` ສົ່ງຄືນເຮັດໄຮ້ທີ່ທີ່ໂຫຼດໂຄງສັນຍາລັກໝົດອາຍຸ, ເວລາ `not_after` ແລະ ຄ່າຫຍໍ້ SHA-256 ຂອງ DER ໂຄງສັນຍາລັກຫົວໃຈ; ບ່ອນເກັບຂໍ້ມູນສາມາດລຶບຕາມເງື່ອນໄຂນີ້ໄດ້ ໂດຍບໍ່ລຶບໂຄງສັນຍາລັກໃໝ່ທີ່ອີກໂກຣັນໜຶ່ງກຳລັງຖືກຕໍ່ອາຍຸໃໝ່ຢ່າງຜິດພາດ.
- `CertLoader` ໂຫຼດໂຄງສັນຍາລັກຕາມເຮັດໄຮ້ທີ່ທີ່ເລືອກໄດ້ ແລະ ລຶບໂຄງສັນຍາລັກທີ່ໝົດອາຍຸ; ທັງສອງແມ່ທິດສົ່ງຄືນ native future ທີ່ບໍ່ມີຂໍ້ຈຳກັດ `Send`, ສອດຄ່ອງກັບ runtime ແບບເສັ້ນຕໍ່ໂກຣັນແຕ່ລະໜ່ວຍ.

ຜົນລັບເປັນໄຟ້ໝາຍເຖິງຄຳຕອບປະຕິເສດຢ່າງຊັດເຈນ ແລະ ຈະຖືກເກັບໂຕ່ຊົ່ວຄາວ; ຂໍ້ຜິດພາດຖືວ່າເປັນຄວາມລົ້ມເຫຼວຊົ່ວຄາວ ແລະ ຈະຖືກລອງໃໝ່ໄວກວ່າ.

## ການນຳໃຊ້

ຕົວຢ່າງຕໍ່ໄປນີ້ສອດຄ່ອງກັບ `examples/file_loader.rs`.

```rust
//! ໂຫຼດໂຄງສັນຍາລັກ ແລະ ກະແຈສ່ວນຕົວໜຶ່ງອັນຈາກໄດເຣັກທໍີທີ່ຕັ້ງຊື່ຕາມຊື່ເຮັດໄຮ້ທີ່.
//!
//! ຕົວເຊື່ອມຕໍ່ສະແດງໃຫ້ເຫັນສອງການເອີ້ນໃຊ້ທີ່ບ່ອນເກັບຂໍ້ມູນຈຳເປັນຕ້ອງປະຕິບັດ: ເມື່ອການເກັບໂຕ່ບໍ່ພົບ ໃຫ້ອ່ານ `<host>.crt` ແລະ
//! `<host>.key`, ເມື່ອໂຄງສັນຍາລັກໃນການເກັບໂຕ່ໝົດອາຍຸ ໃຫ້ລຶບໄຟລ໌ທັງສອງນີ້. future ໃນທີ່ນີ້ບໍ່ຈຳເປັນຕ້ອງໃຊ້ runtime ກໍສາມາດ
//! ດຳເນີນການສຳເລັດໄດ້, ຕົວຢ່າງນີ້ໃຊ້ວົງຈອນ polling ຂະໜາດນ້ອຍເພື່ອຂັບເຄື່ອນມັນ.

use core::{
  future::{Future, ready},
  task::{Context, Poll, Waker},
};
use std::{fs, io, path::PathBuf, pin::pin, time::SystemTime};

use hio_cert_trait::{CertBundle, CertLoader, ExpiredCert};

/// ບ່ອນເກັບໂຄງສັນຍາລັກໃນໄດເຣັກທໍີທີ່ໃຊ້ຊື່ເຮັດໄຮ້ທີ່ເປັນກະແຈ.
struct FileLoader {
  /// ໄດເຣັກທໍີຮາກທີ່ເກັບໄຟລ໌ PEM.
  dir: PathBuf,
}

impl FileLoader {
  /// ໃຊ້ `dir` ເປັນໄດເຣັກທໍີຮາກຂອງໂຄງສັນຍາລັກ.
  fn new(dir: impl Into<PathBuf>) -> Self {
    Self { dir: dir.into() }
  }

  /// ເສັ້ນທາງໄຟລ໌ທີ່ສອດຄ່ອງກັບເຮັດໄຮ້ທີ່ `host` ແລະ ນາມສ່ວນຕໍ່ທ້າຍ.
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
    // ຖ້າໄຟລ໌ບໍ່ມີຢູ່ແລ້ວ ຈະຖືວ່າການລຶບສຳເລັດ; ຂໍ້ຜິດພາດອື່ນໆຈະຖືກສົ່ງໃຫ້ການເກັບໂຕ່ຈັດການ.
    let chain = ignore_missing(fs::remove_file(self.path_of(host, "crt")));
    let key = ignore_missing(fs::remove_file(self.path_of(host, "key")));
    ready(chain.and(key))
  }
}

/// ຖ້າໄຟລ໌ບໍ່ມີຢູ່ແລ້ວ ຈະຖືວ່າການລຶບສຳເລັດ.
fn ignore_missing(res: io::Result<()>) -> io::Result<()> {
  match res {
    Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
    res => res,
  }
}

/// ຂັບເຄື່ອນ future ທີ່ພ້ອມໃຊ້ທັນທີຈົນກວ່າຈະສຳເລັດ.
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
  // ເມື່ອບໍ່ມີເຮັດໄຮ້ທີ່ນີ້ໃນໄດເຣັກທໍີ, ການໂຫຼດຈະສົ່ງຄືນ `Ok(None)`.
  let _bundle = block_on(loader.load(Some("example.com")))?;
  // ຄ່າສົ່ງຄືນເມື່ອໝົດອາຍຸຈະລຶບໂຄງສັນຍາລັກ ແລະ ກະແຈສ່ວນຕົວທີ່ໂຫຼດໄວ້ສຳລັບເຮັດໄຮ້ທີ່ນັ້ນໃນການເກັບໂຕ່.
  block_on(loader.remove(&ExpiredCert {
    host: Some("example.com"),
    not_after: SystemTime::now(),
    sha256: [0; 32],
  }))?;
  Ok(())
}
```
