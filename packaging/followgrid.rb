cask "followgrid" do
  version "0.1.0"
  sha256 "0000000000000000000000000000000000000000000000000000000000000000"

  url "https://github.com/MiicaLabs/followgrid/releases/download/v#{version}/Followgrid_#{version}_aarch64.dmg"
  name "Followgrid"
  desc "Local-first meeting assistant that records calls without a bot"
  homepage "https://github.com/MiicaLabs/followgrid"

  livecheck do
    url :url
    strategy :github_latest
  end

  depends_on arch: :arm64
  depends_on macos: :sonoma

  app "Followgrid.app"

  postflight_steps do
    run "/usr/bin/xattr",
        args:         ["-dr", "com.apple.quarantine", "{{appdir}}/Followgrid.app"],
        must_succeed: false
  end

  caveats <<~EOS
    Followgrid needs macOS 14.2 or later.

    This build is not notarized by Apple, so the cask clears its quarantine flag.
    After an upgrade, macOS may ask again for the microphone, the system audio and
    the keychain.

    Uninstalling keeps your meetings in ~/Library/Application Support/Followgrid.
  EOS
end
