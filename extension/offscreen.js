// Document invisible (offscreen) de l'extension AudioSplit.
//
// Il reçoit le flux audio de l'onglet capturé, le joue dans un AudioContext et
// dirige cette lecture vers l'appareil de sortie choisi grâce à setSinkId().
// Sans ce document, le son de l'onglet capturé serait coupé.

let audioContext = null;
let stream = null;
let source = null;

async function stop() {
  try {
    if (source) {
      source.disconnect();
    }
  } catch (error) {
    // Source déjà déconnectée.
  }
  source = null;

  if (stream) {
    for (const track of stream.getTracks()) {
      track.stop();
    }
    stream = null;
  }

  if (audioContext) {
    try {
      await audioContext.close();
    } catch (error) {
      // Contexte déjà fermé.
    }
    audioContext = null;
  }
}

async function start(streamId, deviceId) {
  await stop();

  // Flux audio de l'onglet (fourni par chrome.tabCapture.getMediaStreamId).
  stream = await navigator.mediaDevices.getUserMedia({
    audio: {
      mandatory: {
        chromeMediaSource: 'tab',
        chromeMediaSourceId: streamId,
      },
    },
    video: false,
  });

  // Lecture du flux vers la sortie choisie. Le son n'est plus joué par l'onglet
  // lui-même : il sort uniquement par cet AudioContext.
  audioContext = new AudioContext();
  source = audioContext.createMediaStreamSource(stream);
  source.connect(audioContext.destination);

  if (deviceId && deviceId !== 'default') {
    await audioContext.setSinkId(deviceId);
  }
  if (audioContext.state === 'suspended') {
    await audioContext.resume();
  }

  const track = stream.getAudioTracks()[0];
  if (track) {
    track.addEventListener('ended', async () => {
      await stop();
      try {
        await chrome.runtime.sendMessage({ type: 'ended' });
      } catch (error) {
        // Le service worker est peut-être inactif : l'état sera corrigé plus tard.
      }
    });
  }
}

chrome.runtime.onMessage.addListener((message, sender, sendResponse) => {
  if (!message || message.target !== 'offscreen') {
    return undefined;
  }

  (async () => {
    try {
      if (message.type === 'start') {
        await start(message.streamId, message.deviceId);
        sendResponse({ ok: true });
      } else if (message.type === 'stop') {
        await stop();
        sendResponse({ ok: true });
      } else {
        sendResponse({ ok: false, error: 'Message inconnu.' });
      }
    } catch (error) {
      await stop();
      sendResponse({
        ok: false,
        error: String(error && error.message ? error.message : error),
      });
    }
  })();

  return true;
});
