# TEMPLATE, NOT PUBLISHED. see the release-and-packaging design ("Homebrew") and gitpoulpi.rb.
#
# Cask for the same tap repository (Casks/gitpoulpi-desktop.rb of the `homebrew-gitpoulpi` repo, installed with
# `brew install --cask <owner>/gitpoulpi/gitpoulpi-desktop`). macOS only: it installs the release's
# "GitPoulpi Desktop.app" bundle. Replace @VERSION@ and the @SHA256_...@ values (first field of each desktop
# archive's .sha256), then `brew install --cask ./gitpoulpi-desktop.rb` and open the app.
#
# The app is not signed with a Developer ID: a cask download is quarantined, so postflight clears the
# quarantine flag (the same thing as right-click > Open the first time). It also rewrites the bundle's
# `.gitpoulpi-dist` marker with channel=homebrew and product=desktop: GitPoulpi Desktop then runs
# `brew upgrade --cask gitpoulpi-desktop` itself and never swaps files behind Homebrew. Only the window is
# linked into the bin folder; the bundle's own gitpoulpi stays inside it, so the terminal formula's is never
# shadowed.
cask "gitpoulpi-desktop" do
  arch arm: "aarch64", intel: "x86_64"

  version "@VERSION@"
  sha256 arm:   "@SHA256_MACOS_ARM64_DESKTOP@",
         intel: "@SHA256_MACOS_X86_64_DESKTOP@"

  url "https://github.com/Poulpi-Lab/GitPoulpi/releases/download/releases/v#{version}/gitpoulpi-desktop-#{version}-#{arch}-apple-darwin.tar.gz"
  name "GitPoulpi Desktop"
  desc "GitPoulpi in a native desktop window, with the same daemon as the terminal UI"
  homepage "https://github.com/Poulpi-Lab/GitPoulpi"

  depends_on macos: ">= :catalina"

  app "gitpoulpi-desktop-#{version}-#{arch}-apple-darwin/GitPoulpi Desktop.app"
  binary "#{appdir}/GitPoulpi Desktop.app/Contents/MacOS/gitpoulpi-desktop"

  postflight do
    bundle = "#{appdir}/GitPoulpi Desktop.app"
    File.write("#{bundle}/Contents/MacOS/.gitpoulpi-dist",
               "version=#{version}\ntarget=#{arch}-apple-darwin\nchannel=homebrew\nproduct=desktop\n")
    system_command "/usr/bin/xattr", args: ["-dr", "com.apple.quarantine", bundle]
  end

  caveats <<~EOS
    GitPoulpi Desktop needs a system git on the PATH (the Xcode command line tools or `brew install git`).
  EOS
end
