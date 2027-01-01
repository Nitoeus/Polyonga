# Polyonga kılavuzu

[English](guide.md) · **Türkçe** · [README'ye dön](../README.tr.md)

## İlk adımlar

İlk açılışta beş adımlık bir **tur**; çevrenize bakmayı, parça eklemeyi, taşımayı, renklendirmeyi ve dışa aktarmayı gösterir. Her adım, siz yapınca kendiliğinden biter. **Turu geç** onu kapatır, Görünüm menüsündeki **Tura başla** geri getirir.

Boş projede ve Dosya menüsünde üç **örnek** vardır. Yeni proje olarak açılırlar, bu yüzden içlerindeki her şeyi değiştirebilirsiniz.

| Örnek | Gösterdiği |
|---|---|
| Köy | Hazır parçalardan bir sahne |
| Fener | Şekiller, değiştiriciler, oyuk, cam ve ışık |
| Yürüyen kişi | **Animasyon** çalışma alanında, üç hareketi olan bir iskelet |

## Pencere

- **Sol:** **Ekle**, **Sahne** ve **Yapay zeka** sekmeleri. **Ekle** sekmesinde şekiller ve bütün parçalar gruplar hâlinde durur; tek arama kutusu hepsinde arar.
- **Orta:** 3D görünüm; üstünde araçlar, altında renkler.
- **Sağ:** seçili olanın ayarları. Panelin yeri sabittir, modelin üstünü örtmez. Bölümleri katlanır; ölçek gibi az gereken ayarlar **Gelişmiş** bölümündedir. Adın yanındaki düğme paneli gizler.
- **Üst:** Dosya, Düzen ve Görünümü içeren **Menü**, geri al ve yinele ile **Model**, **Renk**, **İskelet** ve **Animasyon** çalışma alanları arasındaki geçiş. Panelleri ve araçları değiştirir; model ve görünüm olduğu gibi kalır.
- **Seçimin üstü:** çoğalt, zemine indir, odaklan ve sil. Çoğalt ve sil, panelde adın yanında da vardır.
- **Alt satır:** farenin o anda ne yaptığı, kaç nesne olduğu ve kaçının seçili olduğu.

Görünüm menüsündeki **Kontroller**, fareyi ve bütün tuşları gösterir.

| Tuş | |
|---|---|
| Q W E R B | Seç, taşı, döndür, ölçekle, boya |
| M | Ölç |
| Ctrl + K | Ara |
| F | Seçime odaklan |
| 1, 3, 7 | Önden, sağdan ve üstten görünüm |
| 5 | Perspektifi aç veya kapat |
| Oklar, Page Up, Page Down | Seçimi bir ızgara adımı taşı; seçim yokken görünümü kaydır |
| Sağ tuş + W A S D, Q E | Sahnede gez, alçal ve yüksel; Shift hızlandırır |
| C | Ölçülü kes |
| H | Delik aç |
| G | Kenar düzenlerken kenar kaydır |
| S | Yalnız seçimi göster, sonra yeniden her şeyi |
| Y | Yüzeye kopya serp |
| P | Kopyaları çizgi boyunca diz |
| . , U | Düzenlerken seçimi büyüt, küçült veya bütün parçayı seç |
| [ ve ] (Türkçe klavyede Ğ ve Ü) | Fırçayı küçült, büyüt |
| Tab | Nokta, kenar ve yüzeyleri düzenle |
| Ctrl + C, X, V, D | Kopyala, kes, yapıştır, çoğalt |
| Ctrl + Shift + D | Bağlı kopya |
| Ctrl + R | Son kopyayı tekrarla |
| Ctrl + Shift + C, V | Görünümü kopyala, yapıştır |
| Sürüklerken sayı | Tam miktar |
| Ctrl + G, Ctrl + Shift + G | Grupla, grubu dağıt |
| Delete | Sil |
| Esc | Bulunulan moddan çık veya seçimi bırak |

Görünümde **sağ tık**, farenin altındaki şeye uygun bir menü açar: nesne, nokta, kenar, yüzey veya boş yer. Sağ tuşla sürüklemek görünümü yine döndürür.

Üst çubuktaki **Ara**; şekilleri, değiştiricileri, parçaları, paletleri ve komutları Türkçe ya da İngilizce adıyla ve benzer sözcüklerle bulur. Oklarla seçin, Enter ile çalıştırın. Henüz çalışamayan bir komutun yanında neyin eksik olduğu yazar.

## Model kurma

Soldan bir parçaya veya şekle, sonra koymak istediğiniz yere tıklayın. Nesne, farenin altında ne varsa onun üstüne oturur. R döndürür, Shift + tık art arda koyar, Esc vazgeçer.

Nesneyi sürükleyerek zeminde kaydırın ya da aracın oklarını, halkalarını ve tutamaklarını çekin. Hareketler ızgaraya yapışır; bunu bir anlığına kapatmak için Ctrl'yi basılı tutun.

Tam miktar için **sürüklerken sayı yazın**: 1,25 nesneyi 1,25 m taşır, 45 onu 45° döndürür, 2 iki katına çıkarır. Sayı sürüklediğiniz yöne doğru sayılır, eksi tersine çevirir. Enter veya düğmeyi bırakmak sonucu korur, Esc her şeyi geri koyar. Noktalarda ve bir araçtan sonra çıkan okta da çalışır.

**Mıknatıs düğmesinin** yanındaki menüden adımın boyunu ve başka nelere yapışılacağını seçin: **nokta**, **kenar** ve **yüzey**. Sürüklerken farenin altındaki hedefi turuncu bir halka gösterir. Köşesine yakın tutulan nesne o köşesiyle, diğer durumda altının ortasıyla hedefe oturur; yüzeyde ise üstünde durur.

Tek tık bütün grubu, çift tık içindeki nesneyi seçer. Shift + tık ve kutu çizmek birden çok nesne seçer.

Birden çok şey seçiliyken sağdaki panelde **Hizala** çıkar. Seçilenleri bir kenara veya ortaya hizalar, **Dağıt** ise aralarındaki boşlukları eşitler. Nesnelerde de noktalarda da çalışır.

Paneldeki **Boyut** gerçek ölçüyü metre olarak gösterir; değiştirmek için yenisini yazın. **Ölç aracı (M)** tıkladığınız iki yer arasındaki mesafeyi, üçüncü tıktan sonra da açıyı gösterir. Esc temizler. Ölçüler projeye kaydedilmez.

**Yalnız bunu göster (S)**, rahat çalışmanız için seçim dışındaki her şeyi gizler. Yeniden S veya görünümün üstündeki çubuk hepsini geri getirir. Proje değişmez.

### Referans resim

Görünüm menüsündeki **Referans resim**, modelin arkasında bir çizim veya fotoğraf gösterir; önden, yandan ve üstten birer tane. Seçim yokken pencereye resim sürüklemek de aynısını yapar.

- Yüksekliğini metre olarak yazın, görünümde sürükleyip yerine koyun ve kilitleyin. Üzerinden çizerken **Saydamlık** ve **Modelin önünde** işe yarar.
- PNG ve JPEG dosyaları olur. Resimler projeye kaydedilir ama hiç dışa aktarılmaz.

### Bağlı kopya

**Bağlı kopya (Ctrl + Shift + D)**, aslıyla birlikte değişen bir kopya yapar: evin bir penceresini düzenleyin, bütün pencereler değişsin.

- Yeri, yönü, boyutu ve renkleri kendine aittir. Yüzeyler değişirse yenileri, düzenlediğiniz kopyanın renklerini alır.
- Paneldeki **Hepsini seç** bütün kopyaları bulur, **Bağı kopar** birini diğerlerinden ayırır.
- İskeletli modellerin bağlı kopyası olamaz.

### Sıra ve merdiven

**Kopyayı tekrarla (Ctrl + R)**, son kopyayla aynı adımda bir kopya daha yapar: basamağı Ctrl + D ile çoğaltın, kopyayı yerine taşıyın, sonraki her basamak için Ctrl + R'ye basın. Dönüş ve boyut da tekrarlanır; döndürülmüş bir kopya böylece bir daire çizer.

### Çizgi boyunca dizme

**Çizgi boyunca diz (P)**; çit, yol, ray veya lamba gibi seçtiğiniz şeylerin kopyalarını bir çizgiye dizer. Çizginin geçeceği yerlere tek tek tıklayın; kopyalar ikinci tıklamada görünür.

- **Aralık**, parçalar birbirine değecek gibi başlar. Büyütürseniz arada boşluk kalır.
- **Yola dönsün** ve **Köşeler yumuşak dönsün**, parçaların çizgiyi nasıl izleyeceğini belirler. R her parçayı 90° çevirir.
- Backspace son tıklamayı, Ctrl + Z ise çizgide veya ayarlarında yapılan son değişikliği geri alır; Ctrl + Y onu geri getirir. **Uygula**, Enter veya Esc kopyaları bırakır, **Vazgeç** kaldırır.
- Kopyalar bağlıdır ve tek grupta durur. Paneldeki **Çizgiyi düzenle** (veya sıra seçiliyken P) yolu her zaman değiştirir: noktayı sürükleyin, aradaki küçük noktayı sürükleyerek yenisini ekleyin, noktanın üstünde Delete ile silin. Tek tek taşıdığınız kopyalar o zaman çizgiye geri döner.

### Serpme

**Yüzeye serp (Y)**, ağaç veya taş gibi seçtiğiniz şeylerin kopyalarını tıkladığınız yüzeye dağıtır. Adedi, boyut farkını, rastgele dönmeyi ve eğime göre yatmayı panelden seçin; **Yeniden dağıt** yerlerini karıştırır. **Uygula** veya Esc kopyaları bırakır, **Vazgeç** kaldırır. Kopyalar bağlıdır, tek grupta durur ve her seferinde tek bir yanı kaplar.

## Şekiller

**3B yazı**, sözcükleri gerçek derinlikle yazar. Yazı, yazı tipi, yükseklik ve derinlik; renklendirdikten ve değiştirici ekledikten sonra bile değiştirilebilir. Listede Windows'un kalın yazı tipleri vardır; **Dosyadan…** herhangi bir `.ttf` veya `.otf` açar. En çok 200 harf ve birden çok satır yazılabilir. Harfler projede saklanır, yazı tipi yüklü olmasa da aynı görünür. Harf çiftleri birbirine yaklaştırılmaz.

Her şekil, silindirin kenar sayısı gibi ayarlarını korur. **Şekil çiz** bir çizim alanı açar: tıklayarak nokta ekleyin, sürükleyerek taşıyın, sağ tıkla silin. Çizginize sonra hacim verilir ya da bir eksen etrafında döndürülür.

**Görünüm** şekli düz ya da yumuşak gösterir. Yumuşak şekiller fazladan üçgen olmadan yuvarlak görünür; altındaki açıdan daha keskin kenarlar keskin kalır. Resimler, GLB ve OBJ bu görünümü korur; STL'de yoktur. Yuvarlak kutu yumuşak, diğer her şey düz başlar.

**Görünümü kopyala (Ctrl + Shift + C)** bir şeklin renklerini ve kenar ayarını hatırlar, **Görünümü yapıştır (Ctrl + Shift + V)** bunları seçili bütün şekillere verir. Sağ tık menüsü değiştiricileri de yapıştırabilir; bunlar şeklin kendi değiştiricilerinin yerine geçer. Resimler ve boyama kopyalanmaz.

**Değiştiriciler** şeklin ayarlarını bozmadan onu değiştirir ve yukarıdan aşağıya çalışır:

| Değiştirici | |
|---|---|
| Kenar yumuşat | Keskin kenarları keser veya en çok 8 adımda yuvarlar |
| Aynala | Aynadaki kopyasını ekler |
| Tekrarla, Daire boyunca tekrarla | Sırayla veya bir eksenin etrafında kopyalar ekler |
| Sivrilt, Burk, Bük | Aşağıdan yukarıya biçim değiştirir |
| Düzensiz yap | El yapımı görünsün diye noktaları biraz oynatır |
| Böl | Her yüzeyi parçalara ayırır. **Yumuşak** seçeneği şekli yuvarlar da; verilen açıdan keskin kenarlar keskin kalır |
| Sadeleştir | Üçgenlerin yalnızca bir bölümünü bırakır ve kaç tane kaldığını gösterir. Renk sınırları yerinde kalabilir |

1.2 ve daha eski sürümlerin projelerinde yumuşatılmış kenarlar olduğu gibi kalır. Böyle bir değiştiricinin altındaki **Yeni yöntemi kullan** düğmesi şeritleri eşitler.

**Şekilleri birleştirmek** için önce değişecek olanı, sonra diğerlerini seçin; sağdan birleştirmeyi, kesip çıkarmayı ya da yalnızca kesişimi seçin. Diğerleri sahne listesinde ilkinin altına geçer ve değiştirilmeye devam edebilir. **Geçiş** sıfırdan büyükse şekiller o uzunluk boyunca birbirine akar; keskin kenarlar biraz yuvarlanır ve şekillerin kapalı olması gerekir.

### Kapı ve pencere

**Delik aç (H)** tıkladığınız yüzeyde kapı, pencere, yuvarlak veya kemerli delik açar. Tıklamadan önce ölçüsü ve duvarın kenarlarına uzaklığı görünür; kırmızıysa sığmıyordur. Shift birden fazla açar, Ctrl yapışmadan yerleştirir, Esc vazgeçer.

- **Yerden yüksekliği sabit** delikleri aynı yükseklikte tutar; kapalıyken fareyi izlerler.
- **Oyuk**, yazdığınız derinlikte bir niş açar.
- Delik, sahne listesinde duvarın altında bir nesnedir: taşıyın, boyutunu değiştirin veya silip duvarı kapatın.
- Açık kenarlı şekillerde delik bozuk çıkabilir; panel bunu önceden söyler.
- Yalnızca delik açılır. Hazır kapı ve pencereler parçaların arasındadır.

## Serbest düzenleme

Tab, şeklin noktalarını, kenarlarını ve yüzeylerini düzenlemeye açar. Değiştiriciler ve kesip çıkarılan şekiller, yaptığınız değişikliğin üstünde çalışmaya devam eder. **Şekle geri dön** şeklin ayarlarını geri getirir ve düzenlemeleri siler; **Hepsini uygula** değiştiricilerin sonucunu modele işler.

1, 2 ve 3 ile nokta, kenar veya yüzey seçin. Sağdaki panel ona uygun araçları resmi, tek cümlelik açıklaması ve tuşuyla gösterir; kalanlar **Diğer araçlar** altındadır. Bir araçtan sonra miktarı değiştirmek için görünümdeki oku çekin ya da araçların üstüne yazın; kenar yumuşatırken okun üstünde fare tekerleği yuvarlaklığı değiştirir. W, seçimi taşıyan okları geri getirir.

| Araç | |
|---|---|
| Çıkart (X), içe al (I) | Yüzeyleri dışarı çeker veya küçültür; tek tek ya da birlikte. Açık kenarlar da çıkartılabilir |
| Kenar yumuşat (V) | Kenarları veya yüzeylerin çevresini yuvarlar; noktalarda köşeyi keser |
| Halka kes | Bir kenardan başlayıp çepeçevre keser |
| Kenar kaydır (G) | Seçili kenarları yanlarındaki yüzeylerin üstünde tek okla veya yüzdeyle kaydırır. İki yanındaki yüzeyler dört köşeli olmalıdır |
| Ölçülü kes (C) | Metre olarak verilen mesafeden düz keser: yönü, nereden ölçüleceğini ve kesim sayısını seçin. Modele tıklamak da kesimi yerleştirir, **Eşit böl** parçaları eşitler. Enter keser, Esc vazgeçer |
| Bıçak (K) | Yüzeyin bir yanından öbür yanına tıklayın; istediğiniz kadar yüzeyden geçebilir. Enter keser, Delete son noktayı geri alır, Esc vazgeçer. Yalnızca gördüğünüz yüzeyler kesilir |
| Bağla (J) | Bir yüzeyi iki noktası arasından böler |
| Köprüle | İki açık kenar dizisini birleştirir veya iki yüzey arasında tünel açar |
| Deliği kapat | Seçili kenarlardaki delikleri, seçim yoksa hepsini kapatır |
| Keskin yap | İşaretli kenarlar yumuşak nesnelerde ve GLB'de keskin kalır. İkinci tık işareti kaldırır |
| Halkayı seç (L) | Seçili kenarın devamındaki kenarları ekler |
| Büyüt (.), küçült (,), bütün parça (U) | Seçimi adım adım değiştirir veya bağlı olan her şeyi seçer. **Aynı renk, yön** ve **boyut** benzer yüzeyleri bulur |
| Yumuşak seçim (O) | Yakındaki noktalar da, uzaklaştıkça daha az, birlikte hareket eder |
| Simetri X, Y, Z | Bıçak dışındaki her değişikliği kesikli çizginin öbür yanında da yapar. Kırmızı noktaların karşılığı yoktur, onlar olduğu gibi kalır |
| Yarıyı öbür yana kopyala | İki yanı yeniden eşitler. Seçimin olduğu yarı kalır |

Okların ortasındaki beyaz nokta, noktaları serbestçe taşır; örneğin başka bir noktanın üstüne.

## Heykel

Panelin altındaki **Heykel** düğmesi nesneyi fırçalarla şekillendirmeyi açar. Şeklin ayarları ve değiştiricileri modele işlenir; geri al onları geri getirir. Her fırça darbesi tek bir geri alma adımıdır.

| Fırça | |
|---|---|
| Şişir | Yüzeyi dışarı iter, Ctrl ile içeri |
| Düzle | Çıkıntıları düzler |
| Yumuşat | Yüzeyi gevşetir. Shift, her fırçada bunu yapar |
| Sıkıştır | Kıvrım için yüzeyi toplar, Ctrl ile açar |
| Tut çek | Yüzeyin bir parçasını fareyle birlikte çeker |

Halka fırçanın boyutunu gösterir, simetri onu öbür yanda da uygular. Fırçalar yalnızca noktaları oynatır, yenisini eklemez; bu yüzden az yüzeyli bir şekilde önce **Yüzeyi eşit böl** gerekir. Kapalı bir şekli seçilen boydaki yüzeylerle kaplar; keskin kenarlar biraz yuvarlanır.

## Şekil anahtarları

Şekil anahtarları (blend shape), aynı şeklin başka biçimleridir: gülümseme, kapalı göz veya ezik bir kutu gibi. Sağdaki panelin sonlarında durur.

1. **Şekil anahtarı ekle** düğmesine basın. Noktalar hemen düzenlenebilir; üstteki çubuk hangi biçimi değiştirdiğinizi gösterir.
2. Noktaları taşıyın veya fırçaları kullanın. Yalnız bu biçim değişir, normal şekil olduğu gibi kalır.
3. **Biçim tamam** düğmesine basın. Biçimin kaydırıcısı onu artık karıştırır; birkaç biçim üst üste eklenir.

- Kalem biçimi yeniden düzenler. Adında `smileLeft` gibi bir yan varsa simetri düğmesi aynı biçimi öbür yan için yapar.
- Kesme gibi yüzeyleri değiştiren işlemler bütün biçimlerde korunur.
- **Animasyon** alanında her biçimin, bulunulan karedeki değerini ayarlayan bir kaydırıcısı vardır. İskelet yoksa **Şekil anahtarlarını canlandır** bir klip başlatır.
- Bir modelin, biçimleri aynı adı taşıyan parçaları birlikte hareket eder.
- GLB ve FBX dosyaları biçimleri içerir; oyun motorları onları blend shape veya morph target olarak gösterir.

## Model kontrolü

Sağdaki panel, seçili modelde delik, ters yüzey, alansız yüzey veya ikiden çok yüzeyli kenar olup olmadığını söyler. Oyun motorları ve 3D yazıcılar bunlarla sorun yaşar. **Göster** onları görünümde işaretler, **Düzelt** ise fazla yüzeyli kenarlar dışında hepsini onarır. Sorun şeklin ayarlarından veya değiştiricilerinden geliyorsa şekil o zaman serbest modele dönüşür.

## Renkler

Renk alanında bütün renkler ve hazır paletler soldadır. Sağda modeli renklendirmenin üç yolu durur:

- **Parçayı renklendir**: tıkladığınız parça tek renk olur. Seçili rengin ayarları altındadır.
- **Fırçayla boya**: modelin üstüne elle çizersiniz, bkz. [Boyama](#boyama).
- **Resim kapla**: yüzeye PNG veya JPEG dosyası koyarsınız, bkz. [UV ve doku](#uv-ve-doku).

Renkler model kurarken de kullanılabilir:

Görünümün altındaki renkler projeye aittir. Sığmayacak kadar çoksa bir ok kalanları gösterir. Bir renge tıklamak seçimi boyar; grupta önce boyanacak parçaya çift tıklayın. Boya aracında tıklamak veya sürüklemek farenin altındakini boyar, Alt + tık renk alır. Kalem, bir rengi kullanıldığı her yerde değiştirir; metal, pürüz ve parlama da renge dahildir. Palet düğmesi bütün standart renkleri birden değiştirir.

**Mat, Metal, Cam** ve **Işıklı**, seçili renk için hazır yüzeylerdir; **Opaklık** ve altındaki kaydırıcılar bunları ayrıca değiştirir. Yüzey renge aittir, bu yüzden o rengi kullanan bütün nesneler değişir. Bir nesnenin birkaç saydam yüzeyi arka arkaya geldiğinde yalnız en yakın dış ve iç yüzeyin doğru görünmesi kesindir.

Görünümün üstündeki veya Görünüm menüsündeki **Gündüz, Stüdyo, Gün batımı** ve **Gece**, görünümün ve resimlerin ışığını değiştirir. Dışa aktarılan modeller ışık içermez.

### UV ve doku

Bir resmin yüzeyde nereye geleceği bilinmelidir. Polyonga bunu kendisi hesaplar: bir veya daha çok şekil seçin, sağda **Resim kapla**'ya tıklayıp bir PNG veya JPEG seçin. **Otomatik aç**, düz açılmış yüzeyi modelin yanında gösterir; görünümün üstündeki **Model** ve **Model + UV** onu gizler ve gösterir.

- Yeşil parçalar biçimini korur, kırmızılar gerilmiştir. Daha küçük **Kesme açısı °** daha çok parça ve daha az gerilme verir. Parçalar çakışmaz; tek istisna, kendi kendini kesen bir yüzeydir.
- **Dama** yüzeyin ne kadar düzgün olduğunu gösterir. **Resim seç…** üzerine resim koyar; dosyayı pencereye sürüklemek de aynısını yapar. Resmin bir kenarı en çok 4096 piksel olabilir.
- **Tekrar** resmi döşer. Resmin saydam yerlerinde şeklin rengi görünür.
- UV, şekli ve değiştiricilerini izler. Belli bir açılım için çizilmiş resim, şekil çok değişince kayar.
- Parçalar henüz elle taşınamaz.

### Boyama

Renk alanında **Fırçayla boya**'ya, birden çok parça varsa sonra boyayacağınız parçaya tıklayın. Gerekirse yüzey kendiliğinden açılır ve şekle 1024 × 1024 piksellik bir resim verilir. Her fırça darbesi tek bir geri alma adımıdır.

| Araç | |
|---|---|
| Fırça | Seçili renkle boyar |
| Doldur | Tıklanan yüzey parçasını boyar, Shift ile bütün şekli |
| Yumuşat | Boyayı bulanıklaştırır |
| Sil | Şeklin kendi rengini geri getirir |

- Panel, fırça darbesinin nasıl görüneceğini gösterir. Boyutu `[` ve `]` tuşları da değiştirir; Türkçe klavyede bunlar Ğ ve Ü'dür.
- Son kullandığınız renkler yeniden sunulur. Alt, farenin altındaki rengi alır; paletten bir renge tıklamak onu seçer. Sağ tuş görünümü döndürür, simetri darbeleri öbür yanda da uygular.
- Kendi seçtiğiniz resmin önce kopyası alınır, aslı değişmez.
- Noktalar oynayınca, örneğin heykel yaparken, boya yerinde kalır. Şeklin yüzeyleri değişirse boya en yakın yerlere taşınır ve Polyonga bunu bildirir. O değişikliği geri almak boyayı aynen geri getirir. Büyük değişiklikler boyayı bulaştırabilir.
- Boyalı projeler eski sürümlerde açılmaz.

### Pişirme

**Resim kapla** altındaki **Tek dokuya pişir…**, seçimden bütün renkleri, dokuları ve boyayı tek resimde toplayan yeni bir nesne yapar. Oyun motorları için uygundur. Asıl nesneler yalnızca gizlenir, tek bir geri alma her şeyi geri getirir.

- **Resim boyutu**: 512, 1024 veya 2048 piksel. Panel bir metreye yaklaşık kaç piksel düştüğünü gösterir; daha ince resim için tek seferde daha az nesne pişirin.
- **Köşe gölgesi (AO)**, birbirine yakın yüzeyleri koyulaştırır. *Güç* koyuluğu, *Mesafe* gölgenin ne kadar uzağa ulaştığını belirler.
- Arka planda çalışır. **Vazgeç** veya Esc durdurur; bu sırada proje değişirse yeniden başlatmak gerekir.
- Metal, pürüz, parlama ve cam yüzeylerin özelliği olarak kalır, bu yüzden GLB dosyasında yine birden çok malzeme olabilir.
- Yeni nesne, asıllarda sonradan yapılan değişiklikleri izlemez. İki renk arasındaki çizgiler biraz daha yumuşak görünebilir.
- Pişmiş nesne içeren projeler eski sürümlerde açılmaz.

## İskelet ve poz

**İskelet** alanında modele kemik eklenir ve poz verilir. Model ön görünüme (1) bakmalıdır.

1. Modeli seçin, **İnsan**, **Dört ayak** veya **Basit** şablonunu seçip **İskeleti oturt**'a basın. Birden çok seçili nesne tek grup olur.
2. **Eklemler** altında işaretleri eklemlerin yerine sürükleyin. *Simetri* öbür yanı da taşır. İşaret, altındaki şeklin ortasına oturur; Ctrl ile derinliğini korur.
3. **Poz** altında bir işareti sürükleyin veya kemiğin halkalarını çevirin. El veya ayak, bütün kolu veya bacağı yanında götürür. *Pozu aynala* aynısını öbür yanda yapar.
4. Bir eklem kötü bükülüyorsa **Ağırlık** altında her kemiğin yüzeyi ne kadar oynatacağını boyayın.

- **Kemik ekle** seçili kemiği sürdürür, örneğin kuyruk veya kulak için. **Karşı tarafa kopyala** bir yanı öbür yanda yineler.
- Modelin noktaları kemiklerini kendiliğinden bulur, her biri en çok dört tane. Zırh veya robot parçası gibi sert şeyler için parçaya tıklayıp **Bağlama** altında **Tek kemik** seçin.
- Bir parçanın büküleceği yerde nokta olmalıdır. Dirsek veya diz yassılaşırsa oraya bir halka kesimi ekleyin.
- Şablonlar yaygın gövdeler içindir. Alışılmadık gövdelerde işaretleri elle düzeltin veya basit zincirle başlayın.
- Resimler, OBJ ve STL pozu gösterir. GLB dosyası kemikleri ve modelin temel duruşunu içerir; seçenek için **Dışa aktarma** bölümüne bakın.
- Bir parçayı düzenlerken, yontarken veya boyarken model pozsuz durur. **Pozu sıfırla** pozu tümüyle kaldırır.
- İskeletli projeler eski sürümlerde açılmaz.

### Ağırlık boyama

Listeden veya modelin üzerinden bir kemiğe tıklayın. Bir yer ne kadar parlaksa bu kemik orayı o kadar oynatır.

- **Ekle** kemiğin payını artırır, **Azalt** düşürür, **Yumuşat** bütün kemikleri dengeler ve keskin katlarda işe yarar. Sürüklerken Ctrl tersini yapar, Shift yumuşatır. Alt ile tıklamak imlecin altındaki kemiği seçer.
- *Simetri* öbür yanı oradaki kemikle boyar.
- Poz verilmişken de boyayabilirsiniz. Model, düğmeyi bırakınca yeniden bükülür.
- Ağırlıklar parçanın noktalarına yazılır. Büyük yüzler kaba sonuç verir; önce onları bölün.
- Boyanan parça, siz boyayana kadar taşınan eklemlere ve yeni kemiklere uymaz. **Otomatik ağırlık** bütün modeli, **Bağlama** altındaki **Otomatik** tek parçayı başa döndürür.

### Kayıtlı pozlar

**Poz** altında bir ad yazıp **Pozu kaydet**'e basın. Ad yazmazsanız poz numara alır; var olan bir ad o pozun yerine geçer.

- Poza dönmek için ona tıklayın. Küçük düğmeler pozu aynalı uygular veya siler. Adını değiştirmek için poza geçin, yeni adı yazın ve **Yeniden adlandır**'a basın.
- **Sağ ve solu değiştir** şimdiki pozu aynalar.
- Pozlar tek bir projedeki tek bir iskelete aittir. Henüz başka modele taşınamaz.

## Animasyon

**Animasyon** alanında modelin kemikleri hareket eder. Önce iskelet gerekir.

1. Soldaki **Yeni klip** düğmesine basın. Klip bir saniyedir ve ilk karesi şimdiki pozu tutar.
2. Görünümün altındaki zaman çizelgesinde ileri bir kareye tıklayıp modele poz verin. Poz anahtar olur.
3. Oynatmak için Boşluk tuşuna basın.

İnsan iskeletinde **Hazır hareketler** vardır: **Bekleme**, **Yürüme**, **Koşma** ve **Zıplama**. Modelin boyuna uyar ve sıradan birer klip olurlar; her anahtarı değiştirebilirsiniz.

| Tuş | |
|---|---|
| Boşluk | Oynat veya durdur |
| Sol, Sağ | Bir kare geri veya ileri |
| Aşağı, Yukarı | Önceki veya sonraki anahtar |
| Home, End | İlk veya son kare |
| K | Anahtar ekle |
| Ctrl + C, V | Seçili anahtarları kopyala, bulunulan kareye yapıştır |
| Delete | Seçili anahtarları sil |

- **Zaman çizelgesi:** Anahtarı olan her kemiğin bir satırı vardır, **Tümü** hepsini temsil eder. Anahtarları sürükleyerek taşıyın, kutu çizerek birkaçını seçin, Ctrl veya Shift ile seçime ekleyin. Ctrl ve fare tekerleği yakınlaştırır.
- Sağdaki **Sonraki anahtara geçiş**, seçili anahtarların nasıl süreceğini belirler: yumuşak, düz, hızlanan, yavaşlayan veya basamak.
- **Tekrarlanır** sonu başa bağlar: son kare yine ilk karedir. Altındaki satır, klibin orada sıçrayıp sıçramadığını ve hangi kemiğin sıçradığını yazar. **Sonu başa bağla**, buna yol açan son karedeki anahtarları kaldırır.
- **Klibi aynala** bütün anahtarlarda sağ ile solu değiştirir.
- Çizelgenin üstündeki iki kareli düğme, bulunulan karenin önceki ve sonraki pozunu soluk gösterir: önceki turuncu, sonraki mavidir. Klip oynarken gizlenirler.
- Kliplerin altındaki **Kayıtlı pozlar**, tıklayınca anahtar olur.
- Çizelgenin üstündeki yuvarlak düğme, pozların hemen anahtar olup olmayacağını belirler. Kapalıyken pozu tutmak için K tuşuna basın; kare değişince poz kaybolur.
- Anahtarlar, kemik adları aynı olan başka modellere de uyar.
- Oynatmak projeyi değiştirmez ve geri al listesine bir şey eklemez.
- GLB dosyası bütün klipleri içerir. Resimler **İskelet** alanındaki pozu gösterir.
- Ayaklar yere sabitlenmez. Kaydıkları yerde yeniden poz verin. Hazır hareketler yerinde durur; modeli ilerletmek oyunun işidir.
- Klipli projeler eski sürümlerde açılmaz.

## Kendi parçalarınız

Bir şey seçip Düzen menüsünden **Parça olarak kaydet**'e tıklayın. Parça, adını verdiğiniz pakete eklenir. Her paket `%APPDATA%\polyonga\kits` klasöründe tek bir JSON dosyasıdır, bu yüzden paylaşılabilir; Dosya menüsündeki **Parça paketi ekle** başkasınınkini ekler. Parçalar renklerini korur; metal, cam, doku ve iskeleti korumaz.

## Dosyalar

- **Projelerin** uzantısı `.polyonga`'dır. Kendi paketleriniz dışında her şeyi içerir. Projeler JSON metnidir; resim içerenler, aynı metni taşıyan ikili dosyalardır.
- **Model ekle**, bir `.glb`, `.fbx` veya `.obj` dosyasının ya da başka bir projenin nesnelerini açık projeye koyar. Sınır 200.000 yüzeydir. OBJ renkleri yanındaki `.mtl` dosyasından gelir; dokuları alınmaz.
- **Dosyaları pencereye sürükleyerek** proje açın, model veya paket ekleyin ya da seçime `.png` veya `.jpg` resmi koyun.
- Referans resim, bağlı kopya, 3B yazı, çizgiye dizilmiş kopya veya şekil anahtarı içeren projeler eski sürümlerde açılmaz.
- **Kopyala ve yapıştır** iki pencere arasında da çalışır.

| Dışa aktarma | |
|---|---|
| GLB | Unity, Unreal Engine, Godot ve Blender için en iyisi; renk, metal, parlama, opaklık, UV, doku, iskelet ve klipler dahil |
| FBX | Unity, Unreal Engine, Maya, 3ds Max ve Blender için; GLB ile aynı şeyleri taşır, resimler dosyanın içindedir, Unity için ayrıca yanında durur. Pürüz ve metal yalnızca yaklaşıktır |
| OBJ | Eski programlar için; renkler yanındaki `.mtl` dosyasındadır, doku yoktur |
| STL | 3D baskı için, renksiz. Polyonga'daki bir metre 1000 mm'dir; baskı programında küçültün |
| Resim veya sprite | Saydam arka planlı PNG; 1, 4, 8 veya 16 yön yan yana |
| Döner tabla | Dönen modelin saniyede 24 resimli hareketli PNG'si. Tarayıcılar oynatır; bazı programlar yalnız ilk resmi gösterir |

### GLB ve FBX dosyası ekleme

Şekiller, gruplar, renkler, yerleşimiyle birlikte PNG ve JPEG dokular, iskelet, ağırlıklar ve klipler gelir. Alınmayanları bir mesaj söyler.

- Kabartma, metal ve ışıma resimleri, noktalara verilen renkler ve iskeleti olmayan hareketler alınmaz.
- Şekil anahtarları kliplerdeki hareketleriyle birlikte gelir.
- Birden çok resmi olan nesne, her resim için ayrı bir nesne olur.
- GLB dosyalarında düz olan dört köşeli yüzeyler geri gelir; geri kalan her şey üçgen kalır. FBX dosyalarında bütün yüzeyler olduğu gibi gelir.
- Keskin köşeleri dahil her yeri yumuşak olan nesneler biraz farklı görünebilir.
- Kliplerde çok anahtar olur, çünkü başka programların kemikleri her karede ölçülür.
- Sıkıştırılmış dosyalar (Draco, meshopt) ve parçaları ayrı duran `.gltf` dosyaları okunamaz. Bunları tek ve sade bir `.glb` olarak kaydedin.
- **FBX** dosyası ikili (binary) ve 2013 veya daha yeni sürüm olmalıdır. Metin olarak yazılmış olanlar okunamaz; ikili olarak yeniden kaydedin. Resimler dosyanın içinde veya yanında durabilir. FBX'te pürüz ve metalin belli bir yeri yoktur, bu yüzden yalnızca yaklaşık gelir.
- Klip katmanları tek bir harekette birleştirilir.

### GLB ve FBX penceresi

Üstte programı seçin. Unity, Unreal ve Godot kendi hazır ayarlarıyla gelir; altındaki her şeyi değiştirebilirsiniz. Önizleme, dosyaya girecek her şeyi gösterir.

| Ayar | |
|---|---|
| Tek parçada birleştir | Her şey tek bir modele dönüşür, renkler malzeme olarak kalır. İskeletli her model kendi parçası olur |
| İskelet ve klipler | İskeleti olan modellerde görünür. Açık: kemikler, ağırlıklar ve bütün klipler yazılır, model temel duruşundadır. Kapalı: yalnızca model, şu anki pozuyla yazılır |
| Yalnızca seçim | Seçili bir şey varsa görünür |
| Merkez | Dosyanın sıfır noktası: projedeki, modelin altının ortası veya modelin ortası |
| Ölçek | Dosyalar metre kullanır ve motorlar bunu bilir; genelde 1 kalır |
| Uzak model | Uzaktan bakış için ek dosyalar: `ad_LOD1.glb`, `ad_LOD2.glb`… Her birinde öncekinin yarısı kadar üçgen vardır. Zaten az üçgenli modellerde şekil gözle görülür bozulur; önizlemeye bakın |
| Çarpışma | Görünmez, basit şekiller: kutu veya modeli saran kabuk. Kabuk çukurları ve kapı boşluklarını kapatır; bu yüzden birleşik modelde her parçaya ayrı şekil daha iyidir. İskeletli modellere eklenmez, oyunlar onları kapsülle hareket ettirir |

- **Unity** GLB için glTFast paketini ister. Çarpışma şekillerini kendisi tanımaz: adında `collision` geçen nesnelere **Mesh Collider** ekleyin. Uzak modelleri bir **LOD Group** içine koyun. glTFast bütün klipleri tekrarlar; zıplama gibi bir kez oynayacak klipleri kopyalayıp kopyada **Loop Time**'ı kapatın.
- **Unity FBX için** paket istemez. Resimler dosyanın yanına `ad_resim.png` olarak kaydedilir ve Unity onları orada bulur; bütün dosyaları projenize birlikte koyun. Yeniden dışa aktarınca resimler de yenilenir, ama elle değiştirilmiş olanın üzerine yazılmaz; modelin artık kullanmadıkları siz silene kadar kalır. İçe aktarma ayarlarındaki **Loop Time** klibi tekrarlatır. Metal, **Extract Materials** ile çıkarılıp **Metallic** değeri yükseltilene kadar mat görünür. Adında `collision` geçen nesneler gizlidir, yalnızca **Mesh Collider** ister. Klipleri olan bir model önce ilk klibin başındaki duruşla görünür.
- **Unreal** çarpışma şekillerini `UCX_` ve `UBX_` adlarından tanır (GLB için 5.4 ve sonrası).
- **Godot** çarpışma şekillerini `-convcolonly` adlarından tanır, `-loop` ile biten klipleri tekrarlar ve uzak modelleri kendisi üretir. FBX'i 4.3 sürümünden beri açar.
- **Blender**, yeni okuyucusuyla FBX dosyalarındaki saydam renkleri dolu gösterir; GLB bunları korur.

Kaydedilmemiş iş her 45 saniyede bir kurtarma dosyasına kopyalanır; kendi dosyanıza dokunulmaz. Program çökerse sonraki açılışta en yeni kopya ile yaklaşık 5 ve 15 dakika önceki kopyalar önerilir. Geri gelen proje kendi dosyasını hatırlar.

Bu sürümle kaydedilen projeler 1.2 ve daha eski sürümlerde açılmaz.

## Yapay zeka ile modelleme

Hepsi ayarlardaki **Yapay zeka ayarları** düğmesinde veya sohbetteki ayar düğmesindedir. Sohbet projeyi değiştirdiyse **Geri al** yaptıklarının hepsini geri alır, **Göster** ise onları seçer.

### Başka programlar, MCP ile

API anahtarı gerekmez; program, oradaki mevcut hesabınızı kullanır. Pencerenin en üstündeki **Program bağla** düğmesine basıp Claude Code, Claude Desktop, ChatGPT ve Codex, Google Antigravity, Gemini CLI, Cursor veya VS Code'un yanındaki **Bağla**'ya basın. Sonra o programı yeniden başlatın. Polyonga onun ayarlarına tek bir kayıt ekler ve eski dosyayı önce `*.polyonga-backup` olarak kopyalar.

Yerel MCP sunucusu destekleyen diğer programlar için **MCP kaydını kopyala**'ya basıp ayarlarına yapıştırın. chatgpt.com gibi siteler yerel sunucuya ulaşamaz.

Sonra bir model isteyin, örneğin "Polyonga'da low poly ahşap bir ev yap". Değişiklikler açık pencerede görünür ve kendi yaptıklarınız gibi geri alınır. Pencere açık değilse yapay zeka bellekteki bir projede çalışır ve onu dosyaya kaydeder.

Yapay zeka yaptığına, modeli dört yandan gösteren tek bir resimde bakar. 500 kenarlı silindir gibi olmayacak bir sayı verirse geçerli aralık ona söylenir ve hiçbir şey değişmez.

Bu programlar dosya da açabilir, kaydedebilir, dışa aktarabilir, kendi paketlerinize parça kaydedebilir ve parça paketi ekleyebilir. Yapay zekanın var olan bir dosyanın üstüne yazmadan veya kaydedilmemiş değişiklikleri bırakmadan önce size sorması gerekir; ama bu, ona verilmiş bir kuraldır, kilit değildir. **Yapay zeka programları açık projeyi düzenleyebilsin** ayarı pencereyle bağlantıyı kapatır.

### Penceredeki asistan

Yapay zekayı sohbetin üstünden seçin. Değiştirmek, aynı proje hakkında yeni bir konuşma başlatır.

| Yapay zeka | Anahtar |
|---|---|
| Claude | `ANTHROPIC_API_KEY` veya `ant auth login` ile oturum |
| Gemini | `GEMINI_API_KEY` |
| ChatGPT | `OPENAI_API_KEY` |
| OpenRouter | `OPENROUTER_API_KEY` |
| DeepSeek | `DEEPSEEK_API_KEY` |
| Mistral | `MISTRAL_API_KEY` |
| Ollama | Gerekmez, bilgisayarınızda çalışır |

**Anahtar dosyasını aç**, anahtarın yazılacağı `%APPDATA%\polyonga\.env` dosyasını açar; ortam değişkenleri de olur. API anahtarları aboneliklerden ayrı ücretlendirilir. **Kullanılabilir modelleri göster**, anahtarınızın kullanabildiklerini listeler; yeni bir model için Polyonga'yı güncellemek gerekmez.

**Başka yapay zeka ekle**, OpenAI uyumlu adresi olan her servisi kabul eder; örneğin `http://localhost:1234/v1` adresindeki LM Studio. Model araç kullanımını desteklemelidir. Resim göremiyorsa önizleme olmadan çalışır.

Küçük yerel modeller modelleme için çoğu zaman zayıftır. Ollama'da bağlam uzunluğunu da artırın, örneğin `OLLAMA_CONTEXT_LENGTH=32768` ile; araçlar kısa bağlama sığmaz.

Claude için Claude Opus 5.6 kullanılır; Anthropic bu modelin verilerini 30 gün saklar. Bir güvenlik filtresi isteği yanlışlıkla durdurursa başka bir Claude modeli cevap verir.

## Ayarlar ve klasörler

| Yer | |
|---|---|
| `%APPDATA%\polyonga\settings.json` | Ayarlar ve son projeler |
| `%APPDATA%\polyonga\kits` | Kendi parça paketleriniz |
| `%APPDATA%\polyonga\recovery*.polyonga` | Kaydedilmemiş işin kopyaları |
| `%APPDATA%\polyonga\polyonga.log` | Hataların teknik ayrıntıları; hata bildirirken işe yarar |

Programı kaldırmak bu klasörü silmez. `POLYONGA_DATA_DIR` başka bir klasör seçer.

## Büyük projeler

Bir proje bir milyon üçgeni ve daha fazlasını taşıyabilir; tek nesnenin sınırı 200.000 yüzeydir. Çok sayıda küçük nesne, birkaç büyük nesne kadar hızlıdır. Bir arada çok fazla kenar seçilince nesneler kenarları yerine bir kutuyla gösterilir.

Oyunlar için zaten daha az üçgen iyidir: **Sadeleştir** değiştiricisi ve GLB penceresindeki **Uzak model** sayıyı azaltır.

## Sorunlar

- **Pencere açılmıyor:** ekran kartı sürücüsünü güncelleyin. DirectX 12 veya Vulkan gerekir.
- **"makes more than 200000 faces":** bir değiştirici çok fazla yüzey üretecekti. Sayısını, düzeyini veya yuvarlaklığını azaltın.
- **Başka bir şey:** günlüğün son satırlarıyla bir [issue](https://github.com/Nitoeus/Polyonga/issues) açın. Klasör adları içerebileceği için önce göz atın.
