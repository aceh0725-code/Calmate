// Shapes of the server's JSON (server/src/*.rs builds them with json!).

export type MealType = 'breakfast' | 'lunch' | 'dinner' | 'snack';
export type Status = 'pending' | 'review' | 'confirmed';

export interface Friend { id: number; nickname: string; kcal_goal: number }
export interface Pending { id: number; user: { id: number; nickname: string } }

/** GET /me */
export interface Me {
  id: number;
  name: string;
  nickname: string;
  kcal_goal: number;
  code: string;
  weight_goal: number | null;
  fast_start: number | null;
  fast_hours: number;
  remind: boolean;
  friends: Friend[];
  incoming: Pending[];
  outgoing: Pending[];
}

export interface Nutrients {
  kcal: number;
  carb: number | null;
  protein: number | null;
  fat: number | null;
  fiber: number | null;
  sugar: number | null;
  sodium: number | null;
}
export type NutrientKey = Exclude<keyof Nutrients, 'kcal'>;

export interface Item extends Nutrients {
  food_id: number | null;
  label: string;
  grams: number;
  source?: string;
  /** The AI's dish name; sent back on edit so the server learns corrections. */
  ai_name?: string | null;
}

export interface Board { x: number; y: number; rot: number; scale: number }

export interface Meal {
  id: number;
  meal_type: MealType;
  status: Status;
  board: Board;
  note: string;
  created_at: number;
  updated_by: number;
  sticker: boolean;
  items: Item[];
  /** Written by the laptop model when it is on. */
  tip?: { ko: string; zh: string } | null;
}

export interface Reaction { from: number; kind: string; at: number }
export interface Exercise { id: number; kind: string; minutes: number; kcal: number }

/** GET /days/:day */
export interface Day {
  day: string;
  meals: Meal[];
  total_kcal: number;
  reactions: Reaction[];
  water_ml: number;
  weight: number | null;
  exercises: Exercise[];
  burned: number;
  last_weight: number | null;
}

/** GET /history: one row per day */
export interface HistoryRow {
  day: string;
  kcal: number;
  carb: number;
  protein: number;
  fat: number;
  fiber: number;
  sugar: number;
  sodium: number;
  meals: number;
  water_ml: number;
  weight: number | null;
  burned: number;
}

/** GET /foods?q= */
export interface Food extends Nutrients {
  id: number;
  name: string;
  maker: string | null;
  unit: string;
  amount: number;
}

/** A meal to put in the offline outbox. */
export interface NewMeal {
  day: string;
  meal_type: MealType;
  owner?: number;
  photo: Blob;
  sticker?: Blob | null;
  items?: Item[];
  note?: string;
  /** `items` is the phone's own dish guess: saved for review, not as confirmed. */
  guess?: boolean;
}
/** A meal waiting in the outbox: `key` is its IndexedDB key, `at` when it was queued (ms). */
export interface Queued extends NewMeal { key: number; at: number }
/** A queued meal as the screens show it. */
export interface LocalMeal extends Queued { photoUrl: string; stickerUrl: string | null }
