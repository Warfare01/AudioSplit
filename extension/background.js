// Service worker de l'extension AudioSplit.
//
// Il reçoit les demandes de la popup, récupère l'identifiant de flux de l'onglet
// (chrome.tabCapture) et pilote le document invisible (offscreen.html) qui joue
// le son de l'onglet vers l'appareil de sortie choisi.

const OFFSCREEN_PATH = 'offscreen.html';

// Vrai si le document invisible existe déjà.
async function hasOffscreen() {
  if (chrome.runtime.getContexts) {
    const contexts = await chrome.runtime.getContexts({
      contextTypes: ['OFFSCREEN_DOCUMENT'],
      documentUrls: [chrome.runtime.getURL(OFFSCREEN_PATH)],
    });
    return contexts.length > 0;
  }
  return await chrome.offscreen.hasDocument();
}

// Crée le document invisible si nécessaire.
async function ensureOffscreen() {
  if (await hasOffscreen()) {
    return;
  }
  await chrome.offscreen.createDocument({
    url: OFFSCREEN_PATH,
    reasons: ['USER_MEDIA'],
    justification:
      "Lire le son de l'onglet vers l'appareil de sortie choisi par l'utilisateur.",
  });
}

async function closeOffscreen() {
  try {
    if (await hasOffscreen()) {
      await chrome.offscreen.closeDocument();
    }
  } catch (error) {
    // Le document est peut-être déjà fermé : rien à faire.
  }
}

// État de la capture en cours : { tabId, title, deviceId, deviceLabel } ou null.
async function getState() {
  const data = await chrome.storage.session.get('capture');
  return data.capture || null;
}

async function setState(state) {
  if (state) {
    await chrome.storage.session.set({ capture: state });
  } else {
    await chrome.storage.session.remove('capture');
  }
  await chrome.action.setBadgeText({ text: state ? 'ON' : '' });
  if (state) {
    await chrome.action.setBadgeBackgroundColor({ color: '#5353D4' });
    await chrome.action.setBadgeTextColor({ color: '#FFFFFF' });
  }
}

// Arrête la capture en cours (si elle existe) et ferme le document invisible.
async function stopCapture() {
  const state = await getState();
  try {
    await chrome.runtime.sendMessage({ target: 'offscreen', type: 'stop' });
  } catch (error) {
    // Aucun document invisible ouvert : rien à arrêter.
  }
  if (state) {
    await setState(null);
  }
  await closeOffscreen();
}

chrome.runtime.onMessage.addListener((message, sender, sendResponse) => {
  // Les messages qui visent le document invisible ne concernent pas le service worker.
  if (!message || message.target === 'offscreen') {
    return undefined;
  }

  (async () => {
    try {
      if (message.type === 'start') {
        await stopCapture();

        // Identifiant de flux de l'onglet actif (l'utilisateur vient de cliquer
        // sur l'icône de l'extension : l'autorisation activeTab est accordée).
        const streamId = await chrome.tabCapture.getMediaStreamId({
          targetTabId: message.tabId,
        });

        await ensureOffscreen();
        const response = await chrome.runtime.sendMessage({
          target: 'offscreen',
          type: 'start',
          streamId,
          deviceId: message.deviceId,
        });
        if (!response || !response.ok) {
          throw new Error(
            (response && response.error) ||
              "Le document de capture n'a pas répondu."
          );
        }

        const state = {
          tabId: message.tabId,
          title: message.title || '',
          deviceId: message.deviceId || '',
          deviceLabel: message.deviceLabel || '',
        };
        await setState(state);
        sendResponse({ ok: true, state });
      } else if (message.type === 'stop') {
        await stopCapture();
        sendResponse({ ok: true, state: null });
      } else if (message.type === 'get-state') {
        sendResponse({ ok: true, state: await getState() });
      } else if (message.type === 'ended') {
        // Le flux s'est arrêté tout seul (onglet fermé, navigation…).
        await setState(null);
        await closeOffscreen();
        sendResponse({ ok: true });
      } else {
        sendResponse({ ok: false, error: 'Message inconnu.' });
      }
    } catch (error) {
      sendResponse({
        ok: false,
        error: String(error && error.message ? error.message : error),
      });
    }
  })();

  // Réponse asynchrone.
  return true;
});

// Si l'onglet capturé est fermé, on arrête la capture.
chrome.tabs.onRemoved.addListener(async (tabId) => {
  const state = await getState();
  if (state && state.tabId === tabId) {
    await stopCapture();
  }
});
