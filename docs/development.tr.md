# Polyonga geliştirme

[English](development.md) · **Türkçe** · [README'ye dön](../README.tr.md)

## Derleme ve test

Visual Studio'nun C++ derleme araçlarıyla [Rust](https://rustup.rs) 1.95 veya üstü gerekir.

```powershell
cargo run --release
cargo test --workspace
cargo clippy --workspace --all-targets
cargo fmt --all
```

Arayüz testleri gerçek programı penceresiz çalıştırır, ama ekran kartı sürücüsü ister. `POLYONGA_SHOTS` verilince gördüklerini var olan bir klasöre kaydederler; README resimleri `pictures` testinden gelir:

```powershell
$env:POLYONGA_SHOTS = "$PWD\docs\images"
cargo test -p polyonga --test pictures
```

`POLYONGA_DATA_DIR`, deneme kopyasına kendi klasörünü verir; böylece ayarlarınız olduğu gibi kalır.

Aşağıdaki komut kurulum dosyasını, taşınabilir sürümü ve doğrulama değerlerini `releases/` klasörüne yazar. [Inno Setup 6](https://jrsoftware.org/isinfo.php) gerekir; `-NoInstaller` ile yalnızca taşınabilir sürüm hazırlanır:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\package.ps1
```

## Yapı

| Klasör | İçerik |
|---|---|
| `crates/` | Sorumluluklara bölünmüş program |
| `assets/i18n/` | İngilizce ve Türkçe bütün metinler; her anahtar iki dosyada da bulunur |
| `assets/kits/` | Hazır parça paketleri |
| `assets/palettes.json` | Standart renkler ve paletler |
| `assets/logo/` | Logo |
| `scripts/` | Paketleme ve lisansları toplama |
| `docs/` | Kılavuz ve resimler |

`crates/` içindeki bağımlılıklar yalnızca aşağı doğrudur:

| Bölüm | Sorumluluk |
|---|---|
| `app` | Pencere: görünüm, paneller, iletişim kutuları, ayarlar ve güncelleme |
| `ai` | Yapay zekanın araçları, MCP sunucusu, açık pencereyle bağlantı, diğer yapay zeka programlarını bağlama ve sohbet |
| `render` | Sahneyi çizer, farenin altındakini bulur |
| `export` | GLB, OBJ, STL ve PNG yazar, OBJ okur |
| `core` | Projeler, geri alma, paletler, parça paketleri ve dosyalar |
| `geometry` | Şekiller, değiştiriciler, birleştirme ve serbest düzenleme |

Düğmeler, menüler ve kısayollar bir `Action` oluşturur; bu, karenin sonunda çalışır. Projedeki her değişiklik `Session::edit` üzerinden geçer: başarısız olursa hiçbir şey değişmez, başarılı olursa tek bir geri alma adımıdır. Yapay zeka da aynı işlevleri kullanır, bu yüzden yaptıkları geri alınabilir.

`Evaluator` nesneleri modele dönüştürür ve bunu yalnızca değişenler için yineler.

## Yeni şeyler ekleme

- **Parça:** `assets/kits` içindeki bir dosyada tanımlayın. Programda kaydedilen parça da aynı biçimdedir.
- **Şekil veya değiştirici:** `geometry` içindeki `Shape` veya `Modifier` türüne, ayarlarını `panels/shape_params.rs` veya `panels/modifiers.rs` dosyasına, metinlerini iki dile ekleyin. Testler her birinin kapalı bir model kurduğunu ve metinlerinin bulunduğunu denetler.
- **Yapay zeka servisi veya programı:** servisi `ai/src/chat/providers.rs` dosyasına, programı ayar dosyasıyla birlikte `ai/src/connect/mod.rs` dosyasına ekleyin.
- **Yapay zeka aracı:** `ai/src/tools/schema.rs` içinde tanımlayın, `ai/src/tools/mod.rs` içinde çalıştırın.

## Yeni sürüm

Sürümü `Cargo.toml` içinde değiştirin, `Cargo.lock` da değişsin diye `cargo check` çalıştırın, `CHANGELOG.md` dosyasının başına bölümünü ekleyin ve `v1.0.0` gibi bir etiket gönderin. GitHub Actions test eder, derler ve paketleri o bölümü sürüm notu yaparak yayınlar. Program güncellemeyi deponun ve bu dosyaların adından bulur, bu yüzden adları değişmemelidir. Çatallanan depo, derlerken `POLYONGA_REPO=sahip/ad` ile kendi adını verir.
