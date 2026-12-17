function (selector) {
  'use strict';
  var MARK_ID = 'openmedia-audit-mark';
  var previous = document.getElementById(MARK_ID);
  if (previous) previous.parentNode.removeChild(previous);
  if (!selector) return 'cleared';
  var target = null;
  try {
    target = document.querySelector(selector);
  } catch (e) {
    target = null;
  }
  if (!target) return 'missing';
  target.scrollIntoView({ block: 'center' });
  var rect = target.getBoundingClientRect();
  var mark = document.createElement('div');
  mark.id = MARK_ID;
  mark.setAttribute('aria-hidden', 'true');
  mark.style.cssText =
    'position:absolute;pointer-events:none;box-sizing:border-box;z-index:2147483647;' +
    'outline:3px solid #ff3b30;outline-offset:2px;background:rgba(255,59,48,0.12);' +
    'left:' + (rect.left + window.scrollX) + 'px;top:' + (rect.top + window.scrollY) + 'px;' +
    'width:' + rect.width + 'px;height:' + rect.height + 'px;';
  document.documentElement.appendChild(mark);
  return 'shown';
}
