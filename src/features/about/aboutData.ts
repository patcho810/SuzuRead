export type SourceCategoryKey = "lexicon" | "tokenizer";

export interface SourceCategory {
  key: SourceCategoryKey;
  title: string;
  description: string;
}

export interface AboutSource {
  id: string;
  category: SourceCategoryKey;
  language: string;
  name: string;
  detail: string;
  url: string;
}

export const ABOUT_CATEGORIES: SourceCategory[] = [
  {
    key: "lexicon",
    title: "词典与释义资源 (Lexicons)",
    description: "提供离线查词、多语言释义与词形原形映射支持。",
  },
  {
    key: "tokenizer",
    title: "分词器与形态素分析 (Tokenizers)",
    description: "提供断词、假名注音生成与语法词性标注支持。",
  },
];

export const ABOUT_SOURCES: AboutSource[] = [
  {
    id: "jmdict",
    category: "lexicon",
    language: "日语",
    name: "JMdict（日英）",
    detail:
      "本应用使用 JMdict/EDICT 日英词典文件，该文件归 Electronic Dictionary Research and Development Group (EDRDG) 所有，依据 CC BY-SA 4.0 与 EDRDG 通用词典许可协议使用并定期同步更新。",
    url: "https://www.edrdg.org/edrdg/licence.html",
  },
  {
    id: "ecdict",
    category: "lexicon",
    language: "英语",
    name: "ECDICT",
    detail: "开源英汉离线词典数据（skywind3000/ECDICT），基于 MIT License 授权。",
    url: "https://github.com/skywind3000/ECDICT",
  },
  {
    id: "ipadic",
    category: "tokenizer",
    language: "日语",
    name: "IPAdic / MeCab",
    detail: "日语形态素分析、分词与假名读音标注核心词典。",
    url: "https://taku910.github.io/mecab/",
  },
];

export const ABOUT_LICENSE_NOTE =
  "本应用内置字体基于 SIL Open Font License 1.1 授权（Plus Jakarta Sans、Source Serif 4）。JMdict 词典数据版权归 James William Breen 与 EDRDG 所有（CC BY-SA 4.0），其余词典与分词数据版权归各自开源项目与贡献者所有。";
