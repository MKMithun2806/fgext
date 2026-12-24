# Maintainer: Mitchaster <mitchastertheblaster@gmail.com>

pkgname=fgext
pkgver=0.1.0
pkgrel=1
pkgdesc='CLI installer for Windows game repacks using Proton'
arch=('x86_64')
url='https://github.com/MKMithun2806/fgext'
license=('MIT')
depends=('glibc' 'gcc-libs')
makedepends=('cargo')
optdepends=('7zip: extract additional archive formats')
source=("$pkgname-$pkgver.tar.gz::https://github.com/MKMithun2806/fgext/archive/refs/tags/v$pkgver.tar.gz")
sha256sums=('e485d87674c918d66824b855fd0491f31129736f5c36e84b3db904b9989cd5be')

prepare() {
    cd "$srcdir/$pkgname-$pkgver"
    cargo fetch --locked
}

build() {
    cd "$srcdir/$pkgname-$pkgver"
    cargo build --frozen --release
}

check() {
    cd "$srcdir/$pkgname-$pkgver"
    cargo test --frozen
}

package() {
    cd "$srcdir/$pkgname-$pkgver"
    install -Dm755 "target/release/$pkgname" "$pkgdir/usr/bin/$pkgname"
    install -Dm644 LICENSE "$pkgdir/usr/share/licenses/$pkgname/LICENSE"
}
