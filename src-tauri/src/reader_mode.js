(function () {
  'use strict';
  try {
    var candidates = [];
    var add = function (element, semantic) {
      var text = (element.innerText || element.textContent || '').replace(/\s+/g, ' ').trim();
      var paragraphs = element.querySelectorAll('p').length;
      if (text.length < (semantic ? 300 : 500) || paragraphs < (semantic ? 2 : 3)) return;
      candidates.push({ element: element, text: text, semantic: semantic });
    };
    document
      .querySelectorAll('[itemprop~="articleBody"], article, [role="article"]')
      .forEach(function (element) {
        add(element, true);
      });
    document.querySelectorAll('main, [role="main"]').forEach(function (element) {
      add(element, false);
    });
    if (!candidates.length) return null;
    candidates.sort(function (a, b) {
      return Number(b.semantic) - Number(a.semantic) || b.text.length - a.text.length;
    });
    var article = candidates[0].element;
    var titleNode = article.querySelector('h1') || document.querySelector('h1');
    var title = (titleNode && titleNode.textContent) || document.title || '';
    var text = (article.innerText || article.textContent || '')
      .replace(/[ \t\f\v]+/g, ' ')
      .replace(/\r\n?/g, '\n')
      .replace(/\n{3,}/g, '\n\n')
      .trim();
    return {
      title: title.replace(/\s+/g, ' ').trim().slice(0, 300),
      html: article.innerHTML.slice(0, 100000),
      text: text.slice(0, 30000),
    };
  } catch (_) {
    return null;
  }
})();
