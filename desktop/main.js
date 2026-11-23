const { app, BrowserWindow, Menu } = require('electron');
const path = require('node:path');

function open() {
  const window = new BrowserWindow({
    width: 1440,
    height: 900,
    minWidth: 800,
    minHeight: 600,
    backgroundColor: '#f5f6f5',
    icon: path.join(__dirname, '..', 'build', 'icon.png')
  });
  window.webContents.setWindowOpenHandler(() => ({ action: 'deny' }));
  window.webContents.on('will-navigate', event => event.preventDefault());
  window.loadFile(path.join(__dirname, '..', 'dist', 'index.html'));
}

// macOS routes clipboard and quit shortcuts through the application menu, so it keeps the default one.
if (process.platform !== 'darwin') Menu.setApplicationMenu(null);

app.whenReady().then(() => {
  open();
  app.on('activate', () => {
    if (!BrowserWindow.getAllWindows().length) open();
  });
});

app.on('window-all-closed', () => {
  if (process.platform !== 'darwin') app.quit();
});
