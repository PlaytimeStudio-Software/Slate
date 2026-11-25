# Troubleshooting

## Windows warns when the setup runs

Slate's setup is not code-signed, so Windows SmartScreen shows a warning the first time. Choose **More info**, then **Run anyway**.

## Something went wrong

Slate writes errors, crashes and failed update checks to a log. **Help > Open Error Log Folder** opens the folder; send `errors.log` to Playtime Studio along with what you were doing.

## A script will not open

Slate opens `.slate`, `.fdx`, `.fountain`, `.spmd`, `.txt` and PDF files. A PDF must contain text, not scanned pictures of pages.

## Lost work

- Slate reopens the last draft when it starts.
- **File > Versions** has a copy from every five minutes of writing.

## Where Slate keeps its files

Settings, the last draft, versions and the error log are in `%APPDATA%\Slate`.
