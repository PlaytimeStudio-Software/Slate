# Slate Screenwriting Studio

Slate is a browser-based screenplay editor with a beat board, scene navigation, revision tracking, production reports, and FDX, Fountain, and PDF tools.

## Run locally

Install Node.js 24 or newer. Unzip the download, open a terminal in the `slate` folder, and run:

```sh
npm start
```

If your Node installation has no npm, run `node scripts/build.mjs` and then `node scripts/dev.mjs`.

Open [http://127.0.0.1:4173](http://127.0.0.1:4173). This runs Slate and its session API on your computer. No npm packages or cloud accounts are needed. Normal drafts are stored in the browser. Local collaboration sessions use a SQLite database in the ignored `.slate-data/` directory. You can try a shared session in two tabs on the same computer.

## Test

```sh
npm test
```

The tests cover FDX and Fountain import and export and compare pagination against `tests/fixtures/long.golden.txt`. After an intended layout change, run `UPDATE_GOLDEN=1 npm test` and review the diff of that file.

## Put it on GitHub

Create an empty repository on GitHub. Run these commands in the extracted `slate` directory and replace the URL with your repository's HTTPS or SSH URL:

```sh
git init -b main
git add .
git commit -m "Add Slate Screenwriting Studio"
git remote add origin https://github.com/YOUR-NAME/YOUR-REPO.git
git push -u origin main
```

See [GitHub's guide to adding local code](https://docs.github.com/en/migrations/importing-source-code/using-the-command-line-to-import-source-code/adding-locally-hosted-code-to-github) for authentication and other upload options.

## Optional GitHub Pages publishing

In the repository, choose **Settings → Pages → Build and deployment → Source → GitHub Actions**. In **Actions**, open **Publish Slate to GitHub Pages**, then select **Run workflow**. The deployment links to the published app. The workflow runs on demand, so uploading the repository alone does not publish a site. [GitHub Pages setup](https://docs.github.com/en/pages/getting-started-with-github-pages/configuring-a-publishing-source-for-your-github-pages-site)

GitHub Pages runs Slate's static editor, production tools, and file import/export. Drafts stay in the browser on that site. Use **Export script → Slate backup** to transfer a draft between the original site, a local copy, and Pages. Remote shared sessions and chat require a hosted backend.

## Backend source

`npm run build` bundles the browser app into `dist/server/index.js`, an ES module Worker. The session API needs a Cloudflare D1 database bound as `DB`. Apply the SQL in `drizzle/0000_shared_drafts.sql` before serving the API. [Cloudflare D1 setup](https://developers.cloudflare.com/d1/get-started/)

The published Sites version receives authenticated user IDs from its hosting gateway. On a different host, wire the Worker to that host's verified identity and access checks before enabling collaboration. The local development server uses a loopback-only development identity.

Browser source is in `dist/`, backend source in `worker/`, and build scripts in `scripts/`. The bundled PDF.js files carry their license in `dist/vendor/pdfjs-LICENSE.txt`.
