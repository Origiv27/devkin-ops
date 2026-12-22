import React from 'react';
import ReactDOM from 'react-dom/client';
import App from './app/App';
import { installTauriElectronShim } from './services/tauriElectronShim';
import './index.css';

installTauriElectronShim();

ReactDOM.createRoot(document.getElementById('root')).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>
);
