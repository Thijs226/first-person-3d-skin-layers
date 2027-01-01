# Registry Publishing Setup

This mod can automatically publish new versions to the [Horizon mod registry](https://playhorizon.dev/mods)
when you push a version tag. Here's how to set it up.

## Overview

When you push a tag like `v0.2.2`:

1. **`release.yml`** builds the `.hmod`, validates it, signs it (optional),
   and creates a GitHub Release with the file attached.
2. **`registry-pr.yml`** detects the new release and automatically opens a
   pull request in [horizon-rust/horizon-mods](https://github.com/horizon-rust/horizon-mods)
   with the new version record.

## Required Secrets

Go to your repository **Settings → Secrets and variables → Actions** and add:

### 1. `REGISTRY_PAT` (required for registry PRs)

A GitHub Personal Access Token that can fork and create PRs in `horizon-rust/horizon-mods`.

**How to create:**
1. Go to [GitHub Settings → Developer settings → Personal access tokens → Fine-grained tokens](https://github.com/settings/personal-access-tokens/new)
2. Set **Repository access** to "All repositories" (or select your fork of `horizon-mods`)
3. Set **Permissions → Pull requests** to "Read and write"
4. Set **Permissions → Contents** to "Read and write"
5. Generate the token and add it as `REGISTRY_PAT`

> **Note:** You need to fork `horizon-rust/horizon-mods` to your account first.
> The workflow will create the PR from your fork.

### 2. `MINISIGN_KEY` (optional, recommended)

Your [minisign](https://jedisct1.github.io/minisign/) private key for signing releases.
Signing proves you authored the release and prevents others from publishing
updates in your name.

**How to create:**
```sh
# Install minisign
# macOS: brew install minisign
# Linux: download from https://github.com/jedisct1/minisign/releases

# Generate a new keypair
minisign -G -s horizon-mods.key -p horizon-mods.pub
# Enter a password when prompted

# The private key content goes into MINISIGN_KEY secret:
cat horizon-mods.key
# The public key goes in your registry entry (see below)
cat horizon-mods.pub
```

### 3. `MINISIGN_PASSWORD` (optional)

The password for your minisign private key, if you set one.

## First-Time Setup

### Step 1: Fork horizon-mods

1. Go to [horizon-rust/horizon-mods](https://github.com/horizon-rust/horizon-mods)
2. Click **Fork** to create your own copy

### Step 2: Add your public key to the registry entry

When the first registry PR is created, add your minisign public key to the
entry file (`mods/first_person_3d_skin_layers.toml`):

```toml
key = "RWT...your-public-key..."
```

This ensures all future versions must be signed with your private key.

### Step 3: Push a tag

```sh
git tag v0.2.2
git push origin v0.2.2
```

This triggers the release workflow, which then triggers the registry PR workflow.

## Manual Registry Submission

If you prefer to submit manually or the automation isn't set up:

1. Build and pack the `.hmod` (see README)
2. Create a GitHub Release with the `.hmod` attached
3. Open a PR in [horizon-rust/horizon-mods](https://github.com/horizon-rust/horizon-mods)
   adding a `[[versions]]` record to `mods/first_person_3d_skin_layers.toml`:

```toml
[[versions]]
version = "0.2.2"
published = "2027-01-01"
game = "26.4.1"
file = "first_person_3d_skin_layers-0.2.2.hmod"
sha256 = "..."
changelog = "Description of changes."
```

4. Link the release asset in the PR description:
   `https://github.com/Thijs226/first-person-3d-skin-layers/releases/download/v0.2.2/first_person_3d_skin_layers-0.2.2.hmod`

## Registry Entry Reference

A reference copy of the registry entry is at
[`registry/first_person_3d_skin_layers.toml`](registry/first_person_3d_skin_layers.toml).
Update the `sha256` placeholder with the actual hash before submitting.

## How Owner Auto-Merge Works

For native mods, the registry supports auto-merging owner updates when:
- The repository variable `NATIVE_AUTO_MERGE` is set to `on` in horizon-mods
- The package passes `tools/native-subset` inspection (no `unsafe`, no file/network/process access)

If your mod passes inspection, registry PRs from you (the owner) can be
merged automatically without a reviewer. Otherwise, a maintainer reviews
each PR manually.
