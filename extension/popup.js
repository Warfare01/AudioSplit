// Popup de l'extension AudioSplit : choisir une sortie et envoyer le son de
// l'onglet actif vers cet appareil (ou arrêter l'envoi).

const statusEl = document.getElementById('status');
const deviceEl = document.getElementById('device');
const unlockEl = document.getElementById('unlock');
const toggleEl = document.getElementById('toggle');
const messageEl = document.getElementById('message');

let activeTab = null;
let state = null;
let busy = false;

function showMessage(text, ok) {
  if (!text) {
    messageEl.hidden = true;
    messageEl.textContent = '';
    return;
  }
  messageEl.hidden = false;
  messageEl.textContent = text;
  messageEl.className = ok ? 'message ok' : 'message';
}

function truncate(text, max) {
  if (!text) {
    return '';
  }
  return text.length > max ? text.slice(0, max - 1) + '…' : text;
}

function deviceLabel(device, index) {
  return device.label && device.label.trim() !== ''
    ? device.label
    : `Sortie audio ${index + 1}`;
}

// Liste les sorties audio. Les noms ne sont visibles qu'après avoir obtenu
// l'autorisation micro (bouton « Afficher les noms des appareils »).
async function fillDevices(preferredId) {
  const previous = preferredId || deviceEl.value;
  let outputs = [];
  try {
    const devices = await navigator.mediaDevices.enumerateDevices();
    outputs = devices.filter((device) => device.kind === 'audiooutput');
  } catch (error) {
    showMessage('Impossible de lire la liste des sorties audio : ' + error.message, false);
  }

  const labelsMissing = outputs.some((device) => !device.label);
  unlockEl.hidden = !labelsMissing;

  deviceEl.innerHTML = '';
  if (outputs.length === 0) {
    const option = document.createElement('option');
    option.value = '';
    option.textContent = 'Aucune sortie détectée';
    deviceEl.appendChild(option);
    deviceEl.disabled = true;
    return;
  }

  outputs.forEach((device, index) => {
    const option = document.createElement('option');
    option.value = device.deviceId;
    option.textContent = deviceLabel(device, index);
    deviceEl.appendChild(option);
  });

  const candidates = [previous, preferredId, 'default'];
  const values = [...deviceEl.options].map((option) => option.value);
  for (const candidate of candidates) {
    if (candidate && values.includes(candidate)) {
      deviceEl.value = candidate;
      break;
    }
  }
  deviceEl.disabled = state && activeTab && state.tabId === activeTab.id;
}

function render() {
  const capturingHere = Boolean(state && activeTab && state.tabId === activeTab.id);
  const capturingElsewhere = Boolean(state && !capturingHere);

  if (capturingHere) {
    statusEl.className = 'status active';
    statusEl.textContent =
      `« ${truncate(state.title || 'Cet onglet', 40)} » est envoyé vers : ` +
      `${state.deviceLabel || 'la sortie choisie'}.`;
    toggleEl.textContent = "Arrêter l'envoi";
    toggleEl.className = 'primary stop';
    toggleEl.disabled = busy;
  } else if (capturingElsewhere) {
    statusEl.className = 'status';
    statusEl.textContent =
      `Un autre onglet est déjà envoyé (« ${truncate(state.title || 'onglet', 30)} » ` +
      `vers ${state.deviceLabel || 'une sortie'}). Lancer ici remplacera cette capture.`;
    toggleEl.textContent = 'Remplacer la capture';
    toggleEl.className = 'primary';
    toggleEl.disabled = busy || !deviceEl.value;
  } else {
    statusEl.className = 'status';
    statusEl.textContent =
      "Aucune capture en cours. Le son de cet onglet sortira sur la sortie choisie ci-dessous.";
    toggleEl.textContent = 'Envoyer cet onglet vers cette sortie';
    toggleEl.className = 'primary';
    toggleEl.disabled = busy || !deviceEl.value;
  }
}

async function refreshState() {
  try {
    const response = await chrome.runtime.sendMessage({ type: 'get-state' });
    state = response && response.ok ? response.state : null;
  } catch (error) {
    state = null;
  }
  render();
}

async function onToggle() {
  if (busy) {
    return;
  }
  showMessage('');
  busy = true;
  render();

  const capturingHere = Boolean(state && activeTab && state.tabId === activeTab.id);
  try {
    if (capturingHere) {
      const response = await chrome.runtime.sendMessage({ type: 'stop' });
      if (!response || !response.ok) {
        throw new Error((response && response.error) || "L'arrêt a échoué.");
      }
      state = null;
      showMessage("Envoi arrêté : le son de l'onglet revient sur la sortie normale.", true);
    } else {
      const selected = deviceEl.options[deviceEl.selectedIndex];
      const response = await chrome.runtime.sendMessage({
        type: 'start',
        tabId: activeTab.id,
        title: activeTab.title || '',
        deviceId: deviceEl.value,
        deviceLabel: selected ? selected.textContent : '',
      });
      if (!response || !response.ok) {
        throw new Error((response && response.error) || "La capture a échoué.");
      }
      state = response.state;
      showMessage(
        "Envoi démarré. Le son de cet onglet sort maintenant par la sortie choisie.",
        true
      );
    }
  } catch (error) {
    showMessage(
      'Impossible de capturer cet onglet : ' +
        (error && error.message ? error.message : String(error)),
      false
    );
    await refreshState();
  }

  busy = false;
  if (state && activeTab && state.tabId === activeTab.id) {
    deviceEl.value = state.deviceId || deviceEl.value;
    deviceEl.disabled = true;
  } else if (activeTab && activeTab.id) {
    deviceEl.disabled = !deviceEl.value;
  }
  render();
}

async function unlockLabels() {
  unlockEl.disabled = true;
  try {
    // Autorisation temporaire : sert uniquement à obtenir les noms des sorties.
    const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
    for (const track of stream.getTracks()) {
      track.stop();
    }
  } catch (error) {
    showMessage(
      'Autorisation refusée : les appareils restent numérotés (« Sortie audio 1 », etc.).',
      false
    );
  }
  unlockEl.disabled = false;
  await fillDevices();
  render();
}

async function init() {
  const tabs = await chrome.tabs.query({ active: true, currentWindow: true });
  activeTab = tabs && tabs.length > 0 ? tabs[0] : null;

  if (!activeTab || activeTab.id === undefined) {
    statusEl.textContent = 'Aucun onglet actif détecté.';
    toggleEl.disabled = true;
    return;
  }
  if (!/^https?:|^file:|^ftp:/i.test(activeTab.url || '') && activeTab.url) {
    statusEl.textContent =
      "Cet onglet est une page interne du navigateur : il ne peut pas être capturé. Ouvrez un site web (http ou https).";
    toggleEl.disabled = true;
    return;
  }

  await refreshState();
  await fillDevices(state && state.deviceId ? state.deviceId : undefined);
  render();
}

toggleEl.addEventListener('click', onToggle);
unlockEl.addEventListener('click', unlockLabels);

init().catch((error) => {
  statusEl.textContent = 'Erreur : ' + (error && error.message ? error.message : String(error));
});
