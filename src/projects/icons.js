// The icons a person can give to a project. Without one, it is a folder. The settings keep the name.
import { BookOpen, Briefcase, Code, Database, FlaskConical, Folder, Gamepad2, Globe, Package, Palette, Rocket, Server, ShoppingCart, Smartphone, SquareTerminal, Wrench } from '../ui/icons.js'

export const ICONS = { folder: Folder, code: Code, terminal: SquareTerminal, globe: Globe, phone: Smartphone, server: Server, database: Database, package: Package, book: BookOpen, flask: FlaskConical, palette: Palette, wrench: Wrench, rocket: Rocket, cart: ShoppingCart, work: Briefcase, game: Gamepad2 }

export const iconOf = (name) => (Object.hasOwn(ICONS, name) ? ICONS[name] : Folder)
