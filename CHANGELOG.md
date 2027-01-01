# Changelog · Sürüm geçmişi

## Polyonga 1.4.1

### English

- **FBX for Unity shows its pictures at once:** they are also saved as PNG next to the file, where Unity finds them; **Extract Textures** is no longer needed
- **Collision shapes in Unity are hidden** and ready for a Mesh Collider; before, they showed as a thin veil and caused warnings
- **Safer export:** a PNG that is not from the same model, or that you changed by hand, is not overwritten; when the model file is in use, none of its files change
- **Clearer hints for Unity** in the FBX window and the guide, such as for clips that repeat and for metal

### Türkçe

- **Unity için FBX resimleri hemen görünür:** dosyanın yanına PNG olarak da kaydedilir ve Unity onları orada bulur; **Extract Textures** artık gerekmez
- **Çarpışma şekilleri Unity'de gizli** ve Mesh Collider için hazır; önceden ince bir perde gibi görünüyor ve uyarı veriyordu
- **Daha güvenli dışa aktarma:** aynı modelden çıkmamış veya elle değiştirdiğiniz bir PNG'nin üzerine yazılmaz; model dosyası kullanımdaysa dosyaların hiçbiri değişmez
- **Unity için daha açık ipuçları:** FBX penceresinde ve kılavuzda; örneğin tekrarlayan klipler ve metal için

## Polyonga 1.4.0

### English

- **Tools that explain themselves:** each tool in the panels has a picture, one sentence and its key; tools that are needed rarely are folded away
- **Right-click menu:** offers what fits to the object, point, edge, face or empty space below the pointer
- **Measured cut (C):** straight cuts at a distance in meters, several at once or evenly divided
- **Cut a hole (H):** doors, windows, round and arched holes with one click, with the distances to the edges in sight; each hole can be moved, resized or removed later
- **Slide edges (G):** moves edges over the faces beside them, with an arrow or in percent
- **Smoother editing:** after a tool, one arrow changes the amount in fine steps instead of large jumps
- **Keyboard:** hold the right button and use W A S D, Q and E to fly through the scene; with nothing selected, the arrows move the view
- **Simpler painting:** the Color workspace offers three explained ways: color a part, paint with a brush, or cover with a picture; the brush panel shows a sample stroke and the colors used last, and `[` `]` change the size
- **FBX export:** model, colors, textures, skeleton, weights and clips, with the same presets for Unity, Unreal and Godot as GLB
- **FBX opening:** binary FBX files with their colors, textures, skeletons and clips can be added to a project
- **Linked copies (Ctrl + Shift + D):** change one and all change
- **Scatter on a surface (Y):** spreads copies such as trees or stones, with random size and direction
- **Place along a line (P):** click where a fence, a road or a rail should go, and copies follow the line, around corners or in curves; the line can be changed at any time by dragging its points
- **Shape keys:** other forms of a shape, such as a smile or closed eyes, mixed with sliders and moved in clips; GLB and FBX files take them along in both directions
- **Type while dragging:** a number such as 1.25 while moving, rotating or scaling gives exactly that amount
- **Repeat copy (Ctrl + R):** one more copy, moved and turned as much as the last one, for stairs and rows
- **Copy look (Ctrl + Shift + C, V):** gives other shapes the same colors and edges, and modifiers if wanted
- **3D text:** words with depth in fonts of Windows or from a file; the text can be changed at any time
- **Reference pictures:** a drawing or a photo from the front, the side and the top to model after
- **Selecting:** show only the selection (S), grow (.) and shrink (,), take a whole piece (U), or find faces of the same color, direction or size
- **JPEG pictures** can be opened, also those in GLB files

Projects of older versions still open. Projects with reference pictures, linked copies, 3D text, copies along a line or shape keys do not open in older versions.

### Türkçe

- **Kendini anlatan araçlar:** panellerdeki her aracın resmi, tek cümlelik açıklaması ve tuşu var; az gerekenler katlanmış durur
- **Sağ tık menüsü:** farenin altındaki nesneye, noktaya, kenara, yüzeye veya boş yere uygun olanları sunar
- **Ölçülü kes (C):** metre olarak verilen mesafeden düz keser; art arda veya eşit bölerek
- **Delik aç (H):** tek tıkla kapı, pencere, yuvarlak veya kemerli delik; kenarlara uzaklığı görünür, sonradan taşınır, boyutu değişir veya silinir
- **Kenar kaydır (G):** kenarları yanlarındaki yüzeylerin üstünde okla veya yüzdeyle kaydırır
- **Daha akıcı düzenleme:** bir araçtan sonra tek ok, miktarı büyük sıçramalar yerine küçük adımlarla değiştirir
- **Klavye:** sağ tuş basılıyken W A S D, Q ve E ile sahnede gezilir; seçim yokken oklar görünümü kaydırır
- **Daha kolay boyama:** Renk alanı üç yolu açıklayarak sunar: parçayı renklendir, fırçayla boya veya resim kapla; fırça panelinde örnek darbe ve son kullanılan renkler var, `[` `]` (Türkçe klavyede Ğ Ü) boyutu değiştirir
- **FBX dışa aktarma:** model, renk, doku, iskelet, ağırlık ve klipler; Unity, Unreal ve Godot için GLB ile aynı hazır ayarlar
- **FBX açma:** ikili FBX dosyaları renkleri, dokuları, iskeletleri ve klipleriyle projeye eklenir
- **Bağlı kopya (Ctrl + Shift + D):** birini değiştirince hepsi değişir
- **Yüzeye serp (Y):** ağaç veya taş gibi şeylerin kopyalarını rastgele boy ve yönle dağıtır
- **Çizgi boyunca diz (P):** çitin, yolun veya rayın geçeceği yerlere tıklayın; kopyalar köşeli veya kıvrımlı çizgiyi izler; çizgi sonradan noktaları sürüklenerek değiştirilebilir
- **Şekil anahtarları:** gülümseme veya kapalı göz gibi başka biçimler; kaydırıcıyla karışır, kliplerde hareket eder, GLB ve FBX dosyalarına yazılır ve onlardan okunur
- **Sürüklerken sayı yazma:** taşırken, döndürürken veya ölçeklerken yazılan 1,25 gibi bir sayı tam o miktarı verir
- **Kopyayı tekrarla (Ctrl + R):** son kopya kadar taşınmış ve döndürülmüş bir kopya daha; merdiven ve sıralar için
- **Görünümü kopyala (Ctrl + Shift + C, V):** renkleri ve kenar ayarını, istenirse değiştiricileri başka şekillere verir
- **3B yazı:** Windows yazı tipleriyle veya dosyadan, derinliği olan yazılar; yazı her zaman değiştirilebilir
- **Referans resim:** bakarak model yapmak için önden, yandan ve üstten çizim veya fotoğraf
- **Seçim:** yalnız seçimi göster (S), büyüt (.), küçült (,), bütün parçayı seç (U) veya aynı renk, yön ya da boyuttaki yüzeyleri bul
- **JPEG resimler** açılabilir, GLB dosyalarının içindekiler de

Eski sürümlerin projeleri açılır. Referans resim, bağlı kopya, 3B yazı, çizgiye dizilmiş kopya veya şekil anahtarı içeren projeler eski sürümlerde açılmaz.

## Polyonga 1.3.0

### English

- **Tidier window:** fixed settings on the right, tools with names, sliders, all standard colors in sight, and one menu; the workspaces Model, Color, Skeleton and Animation show only what each needs
- **Modeling:** bridge, fill, merge, knife, soft selection, sculpting, smooth surfaces, snapping, symmetry, align and measure; modifiers keep working while you edit points
- **Better bevels:** even, clean corners with up to 8 rounds; older projects look the same as before
- **Color:** glass, lighting presets, PNG textures, painting directly on the model, and baking colors into one texture
- **Skeletons:** fitted to people and animals, with automatic or painted weights and saved poses
- **Animation:** a timeline with clips and keys, and ready movements for people: idle, walk, run and jump
- **Games:** GLB files with skeletons, clips, simpler versions for far away and collision shapes, with presets for Unity, Unreal and Godot; GLB models can be added to a project
- **First steps:** a short tour, three example projects, and a search for every command with Ctrl + K
- **AI:** 33 tools, among them painting, skeletons and animation; numbers out of range get a clear answer
- **Speed and safety:** faster with large projects, undo without a step limit, and several copies of unsaved work

Projects of older versions still open. Older versions cannot open projects saved with 1.3.0.

### Türkçe

- **Daha düzenli pencere:** sağda sabit ayarlar, adları yazan araçlar, kaydırıcılar, hepsi görünen standart renkler ve tek menü; Model, Renk, İskelet ve Animasyon alanları yalnızca gerekeni gösterir
- **Modelleme:** köprü, doldurma, birleştirme, bıçak, yumuşak seçim, heykel, pürüzsüz yüzeyler, yapışma, simetri, hizalama ve ölçme; noktaları düzenlerken değiştiriciler çalışmaya devam eder
- **Daha iyi kenar yumuşatma:** 8 kademeye kadar eşit ve temiz köşeler; eski projeler eskisi gibi görünür
- **Renk:** cam, hazır ışıklar, PNG dokular, doğrudan modelin üstüne boyama ve renkleri tek dokuya pişirme
- **İskelet:** insanlara ve hayvanlara oturan iskelet, otomatik veya boyanan ağırlıklar ve kayıtlı pozlar
- **Animasyon:** klipli ve anahtarlı zaman çizelgesi, insanlar için hazır hareketler: bekleme, yürüme, koşma ve zıplama
- **Oyunlar:** iskelet, klip, uzak için sade sürümler ve çarpışma şekilleri içeren GLB dosyaları; Unity, Unreal ve Godot için hazır ayarlar; projeye GLB modeli ekleme
- **İlk adımlar:** kısa bir tur, üç örnek proje ve Ctrl + K ile bütün komutlarda arama
- **Yapay zeka:** boyama, iskelet ve animasyon dahil 33 araç; sınır dışı sayılara açık bir cevap
- **Hız ve güvenlik:** büyük projelerde daha hızlı, sınırsız geri alma ve kaydedilmemiş işin birden çok kopyası

Eski sürümlerin projeleri açılır. 1.3.0 ile kaydedilen projeler eski sürümlerde açılmaz.

`Setup`: installer / kurulum · `Portable`: no installation / kurulumsuz · `SHA256SUMS.txt`: checksums / doğrulama değerleri

## Polyonga 1.2.0

### English

- **New look:** floating panels with soft edges and clearer depth, in the dark and light theme
- **Answers:** the chat lists what the AI did in one card; undo a whole answer at once, or show what changed
- **At a glance:** the chat shows which AI is ready, and what is selected
- **Connecting an AI:** a simpler window to use your own program, or to chat in Polyonga
- **Connected programs:** the bar at the top shows whether an AI program is connected

### Türkçe

- **Yeni görünüm:** yumuşak kenarlı, aralıklı paneller ve daha belirgin derinlik, koyu ve açık temada
- **Cevaplar:** sohbet, yapay zekanın yaptıklarını tek kartta listeler; cevabın tamamını tek seferde geri alın veya değişenleri gösterin
- **Bir bakışta:** sohbet hangi yapay zekanın hazır olduğunu ve neyin seçili olduğunu gösterir
- **Yapay zeka bağlama:** kendi programınızı kullanmak veya Polyonga içinde sohbet etmek için daha sade bir pencere
- **Bağlı programlar:** üst çubuk bir yapay zeka programının bağlı olup olmadığını gösterir

`Setup`: installer / kurulum · `Portable`: no installation / kurulumsuz · `SHA256SUMS.txt`: checksums / doğrulama değerleri

## Polyonga 1.1.0

### English

- **Any AI:** the chat works with Claude, ChatGPT, Gemini, Ollama and any other compatible service
- **AI programs:** connect Claude Code and other programs that support MCP from the AI settings
- **Setup:** the chat shows what is missing, such as a key or a model, before you write
- **More room:** the settings of the selection float over the 3D view, only appear when needed, and their groups fold
- **Quick commands:** duplicate, drop to ground, focus and delete right above the selection
- **Names:** the buttons on the left show what they open

### Türkçe

- **Her yapay zeka:** sohbet Claude, ChatGPT, Gemini, Ollama ve uyumlu diğer servislerle çalışır
- **Yapay zeka programları:** Claude Code ve MCP destekleyen diğer programlar yapay zeka ayarlarından bağlanır
- **Kurulum:** sohbet, anahtar veya model gibi eksikleri siz yazmadan önce gösterir
- **Daha geniş alan:** seçimin ayarları 3D görünümün üstünde durur, yalnızca gerekince açılır ve bölümleri katlanır
- **Hızlı işlemler:** çoğalt, zemine indir, odaklan ve sil düğmeleri seçimin hemen üstünde
- **Adlar:** soldaki düğmelerin ne açtığı altında yazar

`Setup`: installer / kurulum · `Portable`: no installation / kurulumsuz · `SHA256SUMS.txt`: checksums / doğrulama değerleri

## Polyonga 1.0.0

### English

- First public release
- **Parts:** seven kits with houses, nature, furniture, vehicles, characters, dungeons and tools, and kits of your own
- **Shapes:** 17 adjustable shapes, drawn outlines, nine modifiers, and joining or cutting shapes
- **Free editing:** points, edges and faces with extrude, inset, subdivide, loop cut and paint
- **Colors:** six palettes, own colors, metal and glow
- **Files:** export as GLB, OBJ, STL, PNG and sprites; add OBJ models and other projects; copy and paste between windows
- **Safety:** undo for every step, and a copy of unsaved work that returns after a crash
- **AI:** Claude Code builds in the open window; a chat uses the Claude API
- **Updates:** tells you when a newer version is on GitHub; downloads only when you press Download, checks the file and reopens the program

### Türkçe

- Herkese açık ilk sürüm
- **Parçalar:** bina, doğa, mobilya, araç, karakter, zindan ve aletlerle yedi paket; ayrıca kendi paketleriniz
- **Şekiller:** ayarlanabilir 17 şekil, elle çizim, dokuz değiştirici, şekilleri birleştirme ve kesme
- **Serbest düzenleme:** noktalar, kenarlar ve yüzeyler; çıkartma, içe alma, bölme, halka kesme ve boyama
- **Renkler:** altı palet, kendi renkleriniz, metal ve parlama
- **Dosyalar:** GLB, OBJ, STL, PNG ve sprite olarak dışa aktarma; OBJ modeli ve başka proje ekleme; pencereler arasında kopyalama
- **Güvenlik:** her adım geri alınır; kaydedilmemiş işin kopyası çökmeden sonra geri gelir
- **Yapay zeka:** Claude Code açık pencerede model kurar; sohbet Claude API'yi kullanır
- **Güncelleme:** GitHub'da yeni sürüm çıkınca haber verir; yalnızca siz İndir deyince indirir, dosyayı doğrular ve programı yeniden açar

`Setup`: installer / kurulum · `Portable`: no installation / kurulumsuz · `SHA256SUMS.txt`: checksums / doğrulama değerleri
