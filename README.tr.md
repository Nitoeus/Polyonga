<div align="center">
  <img src="assets/logo/polyonga.png" alt="" width="96" height="96" />
  <h1>Polyonga</h1>
  <p><strong>Windows için basit, modüler parçalarla low poly 3D modelleme.</strong></p>
  <p>Hazır parça ve şekillerle modelinizi elle kurun<br />ya da aynı düzenlenebilir parçaları kullanan bir yapay zekaya tarif edin.</p>
  <p>
    <a href="https://github.com/Nitoeus/Polyonga/releases/latest"><strong>İndir</strong></a> ·
    <a href="docs/guide.tr.md">Kılavuz</a> ·
    <a href="CHANGELOG.md">Sürüm geçmişi</a> ·
    <a href="LICENSE">GPL-3.0</a>
  </p>
  <p><a href="README.md">English</a> · <strong>Türkçe</strong></p>
</div>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/hero-tr-dark.png" />
    <img src="docs/images/hero-tr-light.png" alt="Polyonga ve parçalarıyla kurulmuş küçük bir bahçe" width="1000" />
  </picture>
</p>

## Neler yapar

### Parçalar ve şekiller

Bir parça seçin, koymak istediğiniz yere tıklayın, bu kadar. Yedi pakette binalar, doğa, mobilya, araçlar, karakterler, zindan parçaları ve aletler var; yaptıklarınız da kendi paketinizin parçası olabilir. Kopyaları bir yüzeye serpin ya da hepsi birlikte değişsin diye bağlayın.

3B yazı dahil 19 şeklin ayarları her zaman değiştirilebilir; her biri düz ya da yumuşak görünebilir. Bir çizgi çizip hacim verin ya da döndürün, şekilleri birbirinden kesin; kenar yumuşatma, tekrarlama, burkma ve bükme gibi değiştiricileri üst üste ekleyin.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/shapes-tr-dark.png" />
    <img src="docs/images/shapes-tr-light.png" alt="Değiştiricilerle kristal halkasına dönüşen tek bir silindir" width="900" />
  </picture>
</p>

### Serbest düzenleme

Her şeklin noktalarını, kenarlarını ve yüzeylerini taşıyın; değiştiricileri çalışmaya devam eder. Yüzey çıkartın, içe alın, kenar yumuşatın, köprüleyin, bıçakla kesin, iki yanı birden düzenleyin, fırçalarla heykel yapın ve yüzeyleri tek tek boyayın. Tek tıkla ilk şekle dönülür.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/mesh-tr-dark.png" />
    <img src="docs/images/mesh-tr-light.png" alt="Bir kulenin yüzeylerini düzenleme" width="900" />
  </picture>
</p>

### Renk, iskelet ve hareket

Paletler bütün modelin rengini bir kerede değiştirir; metal, cam ve ışık da vardır. Doğrudan yüzeyi boyayın veya üstüne resim koyun; düz açılımı program yapar. İskelet, kişiye veya hayvana kendiliğinden oturur; yürüme ve zıplama gibi hazır hareketler, anahtar anahtar değiştirebileceğiniz kliplere dönüşür. Şekil anahtarları gülümseme gibi başka biçimleri modele karıştırır.

### Oyun, baskı ve resim için hazır

Oyun motorları için GLB veya FBX, ayrıca OBJ, 3D baskı için STL ya da 16 yöne kadar resim ve sprite şeridi olarak dışa aktarın. GLB ve FBX modelleri dokuları, iskeletleri, şekil anahtarları ve klipleriyle, OBJ modelleri de renkleriyle projeye eklenebilir.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/sprites-tr-dark.png" />
    <img src="docs/images/sprites-tr-light.png" alt="Bir arabayı sekiz yönden sprite olarak kaydetme" width="900" />
  </picture>
</p>

### Yapay zeka ile modelleme

İstediğiniz yapay zekayı kullanın. Claude Code, ChatGPT, Antigravity, Cursor ve MCP destekleyen her program, açık pencerede gözünüzün önünde model kurabilir; her adımı geri alınabilir. Programın içindeki sohbet aynı işi Claude, Gemini, ChatGPT, Ollama ile yerel modeller veya OpenAI uyumlu herhangi bir servisle yapar. İkisi de isteğe bağlıdır.

Bütün ayrıntılar **[kılavuzda](docs/guide.tr.md)**.

## İndirme

Windows 10 veya 11 (64 bit) ve DirectX 12 ya da Vulkan destekli bir ekran kartı sürücüsü gerekir. [Son sürüm](https://github.com/Nitoeus/Polyonga/releases/latest) sayfasından birini indirin:

| Dosya | |
| --- | --- |
| `Polyonga-*-Setup.exe` | Kurulum, yönetici izni istemez |
| `Polyonga-*-Portable.zip` | Taşınabilir, kurulum gerektirmez |

Dosyalar imzalı değildir, bu yüzden Windows SmartScreen uyarı gösterebilir. İndirdiğiniz dosyayı aynı sürümdeki `SHA256SUMS.txt` ile karşılaştırabilirsiniz:

```powershell
Get-FileHash .\Polyonga-*-Setup.exe
```

## Kullanım

Kısa bir tur ilk adımları gösterir, Dosya menüsünde de üç örnek proje vardır. Soldan bir parça seçin ve yerleştirmek için görünüme tıklayın. Sonra:

| Girdi | |
| --- | --- |
| Sağ tuş, orta tuş, tekerlek | Etrafında dön, kaydır, yakınlaştır |
| <kbd>Q</kbd> <kbd>W</kbd> <kbd>E</kbd> <kbd>R</kbd> <kbd>B</kbd> | Seç, taşı, döndür, ölçekle, boya |
| <kbd>Ctrl</kbd> + <kbd>K</kbd> | Şekil, araç ve komut ara |
| <kbd>F</kbd> | Seçime odaklan |
| <kbd>Tab</kbd> | Nokta, kenar ve yüzeyleri düzenle |
| <kbd>Ctrl</kbd> + <kbd>Z</kbd> | Geri al |

Hepsi Görünüm menüsündeki **Kontroller** penceresindedir. Arayüz Türkçe ve İngilizcedir; koyu ve açık teması vardır.

## Güncelleme

Polyonga açılırken GitHub'da yeni sürüm olup olmadığına bakar ve yalnızca haber verir. Siz **İndir** düğmesine basmadan hiçbir şey indirilmez; kurulum dosyası çalıştırılmadan önce SHA-256 değeriyle doğrulanır. Taşınabilir sürüm bunun yerine indirme sayfasını açar. Denetim ayarlardan kapatılabilir.

## Güvenlik ve gizlilik

- Hesap ve izleme yoktur. Modelleriniz bilgisayarınızda kalır.
- Polyonga internete iki iş için bağlanır: GitHub'da güncelleme aramak ve kullanırsanız sohbet. Sohbet; mesajlarınızı, projenin içeriğini ve önizleme resimlerini seçtiğiniz yapay zeka servisine gönderir; yerel modelde bilgisayarınızda kalırlar.
- Yapay zeka programları yalnızca bu bilgisayar üzerinden, her açılışta değişen gizli bir anahtarla bağlanır. Ayarlardan kapatılabilir. Bir programı bağlamak, yedek aldıktan sonra onun ayarlarına bir kayıt ekler.
- API anahtarları isteğe bağlıdır; yalnızca ortam değişkeninden veya sizin doldurduğunuz `.env` dosyasından okunur ve yalnızca kendi servislerine gönderilir.
- Ayarlar, kendi paketleriniz ve kaydedilmemiş işin bir kopyası `%APPDATA%\polyonga` klasöründedir; **şifrelenmez**.

## Derleme

MSVC derleme araçlarıyla [Rust](https://rustup.rs) gerekir:

```powershell
cargo run --release
```

Testler, paketleme ve kodun yapısı [Polyonga geliştirme](docs/development.tr.md) sayfasındadır.

## Lisans

[GNU GPL v3.0](LICENSE) — © 2026 Nitoeus.

Bütün parçaların lisansları her indirmenin `licenses` klasöründedir. Polyonga ile yaptıklarınız, hazır parçaları içerse de sizindir.
