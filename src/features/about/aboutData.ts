export interface AboutSource {
  name: string;
  detail: string;
  url: string;
}

/**
 * 应用使用的外部资源与许可证说明集中在这里，页面只负责呈现。
 * 这样修改来源链接时不会把内容数据和路由/交互逻辑混在一起。
 */
export const ABOUT_SOURCES: AboutSource[] = [
  {
    name: "JMdict",
    detail: "日语词形、读音与多语言释义，Electronic Dictionary Research and Development Group。",
    url: "https://www.edrdg.org/jmdict/j_jmdict.html",
  },
  {
    name: "IPAdic / MeCab",
    detail: "日语分词所用的形态素词典与分析器资源。",
    url: "https://taku910.github.io/mecab/",
  },
  {
    name: "Plus Jakarta Sans",
    detail: "应用界面字体，SIL Open Font License 1.1。",
    url: "https://fonts.google.com/specimen/Plus+Jakarta+Sans",
  },
  {
    name: "Source Serif 4",
    detail: "阅读正文衬线字体，SIL Open Font License 1.1。",
    url: "https://fonts.google.com/specimen/Source+Serif+4",
  },
  {
    name: "Inter",
    detail: "标签与数字字体，SIL Open Font License 1.1。",
    url: "https://fonts.google.com/specimen/Inter",
  },
];

export const ABOUT_LICENSE_NOTE =
  "随应用打包的字体许可证位于 src/assets/fonts。词典数据版权归各自项目与贡献者所有。";
