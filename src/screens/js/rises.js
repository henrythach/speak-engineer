// Safari measures a word that moves as taller, and then divides the columns of the Words view again. No other browser shows that, so ask for the cause.
b => { document.querySelector(b).click(); const l = document.getAnimations().filter(a => a.effect.target?.matches?.(".it") && a.effect.getKeyframes().some(k => k.transform && k.transform !== "none"));
  return l.length ? `${l.length} words move by themselves in the Words view: Safari puts them in other columns` : ""; }
