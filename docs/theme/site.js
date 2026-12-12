// The guide's header: music2's name links to the website's front page, one folder up from the
// guide (SITE-1, SITE-3). mdBook gives each page path_to_root, the way to the guide's own root.
(() => {
  const title = document.querySelector(".menu-title");
  if (!title || typeof path_to_root !== "string") return;
  const home = document.createElement("a");
  home.className = "m2-home";
  home.href = `${path_to_root}../`;
  home.title = "music2's front page";
  const guide = document.createElement("span");
  guide.className = "m2-guide";
  guide.textContent = "Guide";
  home.textContent = "music2";
  title.replaceChildren(home, document.createTextNode(" "), guide);
})();
