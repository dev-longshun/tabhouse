const DEFAULT_LINKS = [
  { title: "B站创作中心", url: "https://member.bilibili.com/platform/home" },
  {
    title: "抖音创作者中心",
    url: "https://creator.douyin.com/creator-micro/home",
  },
];

const tiles = document.getElementById("tiles");
const editor = document.getElementById("editor");
let links = [];

function favicon(url) {
  const src = new URL(chrome.runtime.getURL("/_favicon/"));
  src.searchParams.set("pageUrl", url);
  src.searchParams.set("size", "48");
  return src.toString();
}

function save() {
  return chrome.storage.local.set({ links });
}

function render() {
  tiles.replaceChildren();
  links.forEach((link, index) => {
    const li = document.createElement("li");
    li.className = "tile";
    const a = document.createElement("a");
    a.href = link.url;
    a.title = link.url;
    const icon = document.createElement("span");
    icon.className = "icon";
    const img = document.createElement("img");
    img.src = favicon(link.url);
    img.alt = "";
    icon.append(img);
    const label = document.createElement("span");
    label.className = "label";
    label.textContent = link.title;
    a.append(icon, label);
    const remove = document.createElement("button");
    remove.className = "remove";
    remove.title = "移除";
    remove.textContent = "×";
    remove.addEventListener("click", () => {
      links.splice(index, 1);
      save().then(render);
    });
    li.append(a, remove);
    tiles.append(li);
  });
  const li = document.createElement("li");
  li.className = "tile";
  const add = document.createElement("button");
  add.className = "add";
  add.innerHTML =
    '<span class="icon">+</span><span class="label">添加快捷方式</span>';
  add.addEventListener("click", () => {
    editor.hidden = false;
    editor.elements.title.focus();
  });
  li.append(add);
  tiles.append(li);
}

editor.addEventListener("submit", (event) => {
  event.preventDefault();
  let url = editor.elements.url.value.trim();
  if (!/^[a-z][a-z0-9+.-]*:/i.test(url)) url = `https://${url}`;
  links.push({ title: editor.elements.title.value.trim(), url });
  editor.reset();
  editor.hidden = true;
  save().then(render);
});

document.getElementById("cancel").addEventListener("click", () => {
  editor.reset();
  editor.hidden = true;
});

chrome.storage.local.get("links").then((stored) => {
  links = Array.isArray(stored.links) ? stored.links : DEFAULT_LINKS.slice();
  render();
});
