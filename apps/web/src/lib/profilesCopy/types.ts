import type { PartColor } from "@/components/brand/partColors";

export interface ProfileCardCopy {
  id: "publishers" | "authors" | "developers" | "ai";
  color: PartColor;
  badge: string;
  title: string;
  pitch: string;
  highlights: [string, string, string];
  ctaLabel: string;
  href: string;
  secondaryLabel: string;
  secondaryHref: string;
}

export interface ProfilesSectionCopy {
  eyebrow: string;
  title: string;
  lead: string;
  cards: ProfileCardCopy[];
}

export interface LearningPathCopy {
  id: string;
  color: PartColor;
  featured?: boolean;
  audience: string;
  title: string;
  summary: string;
  steps: { label: string; href: string }[];
}

export interface DocsLearningCopy {
  eyebrow: string;
  title: string;
  lead: string;
  paths: LearningPathCopy[];
}

export interface LocaleProfilesBundle {
  profiles: ProfilesSectionCopy;
  learning: DocsLearningCopy;
}
