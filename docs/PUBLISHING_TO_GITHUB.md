# Publishing CHRstudioDX on GitHub

The project already contains a README, MIT license, `.gitignore`, contributor guide and a GitHub Actions workflow. These steps publish the source as a new repository.

## 1. Create an empty repository

On GitHub, create a new repository named `CHRstudioDX` (or choose another name). Do not ask GitHub to create an extra README, `.gitignore` or license because those files already exist in this folder.

## 2. Open a terminal in the project folder

Run the following commands from the directory containing `Cargo.toml`:

```bash
git init
git add .
git status
git commit -m "Initial CHRstudioDX Rust release"
git branch -M main
git remote add origin https://github.com/YOUR_GITHUB_NAME/CHRstudioDX.git
git push -u origin main
```

Replace `YOUR_GITHUB_NAME` with your GitHub username and change the repository name in the URL if you chose a different one.

Before `git commit`, read the `git status` output. The `.gitignore` excludes build output and common ROM/graphics files, but still check that you are not committing copyrighted game assets, private files or ROM dumps.

## 3. Generate and commit Cargo.lock

CHRstudioDX is an application, so keeping `Cargo.lock` in the repository makes dependency resolution reproducible. Cargo creates it the first time you run:

```bash
cargo test
```

After that command, commit the generated lockfile:

```bash
git add Cargo.lock
git commit -m "Add Cargo lockfile"
git push
```

Do not hand-write `Cargo.lock`.

## 4. Check the build workflow

The workflow at `.github/workflows/ci.yml` runs `cargo test` and `cargo build --release` on Linux, Windows and macOS after each push and pull request. Open the repository's **Actions** tab on GitHub to see its result.

## 5. Make a release later

When you decide a version is ready, create a Git tag and push it:

```bash
git tag v0.6.9
git push origin v0.6.9
```

The tag is a marker for the source revision. It does not automatically create downloadable compiled binaries; those can be attached to a GitHub Release separately after building the application for each operating system.
